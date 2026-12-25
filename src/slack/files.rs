use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tempfile::NamedTempFile;
use tokio::io::AsyncWriteExt;

use super::core::SlackCore;
use super::error::SlackApiError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadedFile {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// What is shared along with an uploaded file. Unset fields are left to
/// Slack: the title defaults to the file name.
#[derive(Debug, Default)]
pub struct UploadOptions {
    pub title: Option<String>,
    pub initial_comment: Option<String>,
    pub thread_ts: Option<String>,
    pub alt_txt: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DownloadedFile {
    pub id: String,
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mimetype: Option<String>,
    pub size: u64,
}

pub struct SlackFileClient {
    core: Arc<SlackCore>,
}

impl SlackFileClient {
    pub fn new(core: Arc<SlackCore>) -> Self {
        Self { core }
    }

    /// Slack's external upload: reserve an upload URL, stream the file there,
    /// then complete the upload into `channel`. The target and the file are
    /// checked before anything is reserved, the byte count is the reserved
    /// length, and a reservation that is never completed is discarded by
    /// Slack, so a failure leaves nothing behind.
    pub async fn upload(
        &self,
        channel: &str,
        path: &Path,
        options: UploadOptions,
    ) -> Result<UploadedFile> {
        let filename = path
            .file_name()
            .and_then(|name| name.to_str())
            .with_context(|| format!("{} does not name a file", path.display()))?;
        // Checked by path before opening, because opening a FIFO waits for a
        // writer. The length comes from the open handle, so the reservation
        // describes the bytes that are sent.
        let metadata = tokio::fs::metadata(path)
            .await
            .with_context(|| format!("failed to read {}", path.display()))?;
        if !metadata.is_file() {
            anyhow::bail!("{} is not a regular file", path.display());
        }
        let file = tokio::fs::File::open(path)
            .await
            .with_context(|| format!("failed to open {}", path.display()))?;
        let length = file
            .metadata()
            .await
            .with_context(|| format!("failed to read {}", path.display()))?
            .len();
        let conversation = self
            .core
            .conversation("files.completeUploadExternal", channel)
            .await?;

        let mut reservation = json!({ "filename": filename, "length": length });
        if let Some(alt_txt) = options.alt_txt {
            reservation["alt_txt"] = json!(alt_txt);
        }
        let reserved = self
            .core
            .api_call_as(&conversation, "files.getUploadURLExternal", reservation)
            .await?;
        let upload_url = reserved["upload_url"]
            .as_str()
            .context("Missing upload_url in files.getUploadURLExternal response")?;
        let file_id = reserved["file_id"]
            .as_str()
            .context("Missing file_id in files.getUploadURLExternal response")?;

        self.core
            .send_upload(upload_url, file.into(), length)
            .await?;

        let mut shared = json!({ "id": file_id });
        if let Some(title) = options.title {
            shared["title"] = json!(title);
        }
        let mut completion = json!({
            "files": Value::Array(vec![shared]).to_string(),
            "channel_id": conversation.id,
        });
        if let Some(comment) = options.initial_comment {
            completion["initial_comment"] = json!(comment);
        }
        if let Some(thread_ts) = options.thread_ts {
            completion["thread_ts"] = json!(thread_ts);
        }
        let mut response = self
            .core
            .api_call_as(&conversation, "files.completeUploadExternal", completion)
            .await?;
        let files = response
            .get_mut("files")
            .map(Value::take)
            .context("Missing files in files.completeUploadExternal response")?;
        serde_json::from_value::<Vec<UploadedFile>>(files)?
            .into_iter()
            .next()
            .context("files.completeUploadExternal returned no file")
    }

    /// Saves a file Slack hosts to `output`, or under its own name in the
    /// current directory. An existing file is never replaced, and a download
    /// that fails leaves nothing behind.
    pub async fn download(&self, id: &str, output: Option<&Path>) -> Result<DownloadedFile> {
        let (response, token) = self
            .core
            .api_call_with_token("files.info", json!({ "file": id }))
            .await?;
        let file = &response["file"];
        let url = file["url_private_download"]
            .as_str()
            .or_else(|| file["url_private"].as_str())
            .with_context(|| format!("Slack offers no contents to download for {id}"))?;

        let path = match output {
            Some(path) => path.to_owned(),
            None => PathBuf::from(local_name(id, file["name"].as_str())),
        };
        if tokio::fs::try_exists(&path).await? {
            anyhow::bail!(
                "{} already exists; choose another path with --output",
                path.display()
            );
        }

        let mut contents = self.core.fetch_file(url, &token).await?;
        let directory = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        let staged = NamedTempFile::new_in(directory)
            .with_context(|| format!("failed to write to {}", directory.display()))?;
        let mut writer = tokio::fs::File::from_std(staged.reopen()?);
        let mut size = 0;
        while let Some(chunk) = contents
            .chunk()
            .await
            .map_err(|source| SlackApiError::Transport { source })?
        {
            writer.write_all(&chunk).await?;
            size += chunk.len() as u64;
        }
        writer.flush().await?;
        staged
            .persist_noclobber(&path)
            .with_context(|| format!("failed to save {}", path.display()))?;

        Ok(DownloadedFile {
            id: id.to_owned(),
            path,
            mimetype: file["mimetype"].as_str().map(ToOwned::to_owned),
            size,
        })
    }
}

/// The name to save a file under. Whoever shared the file chose its name, so
/// only the last path component counts, and the ID stands in for a name
/// without one.
fn local_name<'a>(id: &'a str, name: Option<&'a str>) -> &'a std::ffi::OsStr {
    name.and_then(|name| Path::new(name).file_name())
        .unwrap_or(id.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_name_cannot_leave_the_directory_it_is_saved_in() {
        for (name, expected) in [
            (Some("report.pdf"), "report.pdf"),
            (Some("../../.ssh/authorized_keys"), "authorized_keys"),
            (Some("/etc/hosts"), "hosts"),
            (Some(".."), "F1"),
            (Some(""), "F1"),
            (None, "F1"),
        ] {
            assert_eq!(local_name("F1", name), expected, "{name:?}");
        }
    }
}
