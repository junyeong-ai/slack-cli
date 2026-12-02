//! A message's computed `date` is read in the system time zone, the zone a
//! `YYYY-MM-DD` argument is read in, and JSON carries the offset that names
//! the instant.

use serde_json::{Value, json};
use wiremock::matchers::{path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// US Eastern as a POSIX rule, which every platform reads from `TZ` without a
/// time zone database. Daylight saving puts summer and winter at different
/// offsets.
const EASTERN: &str = "EST5EDT,M3.2.0,M11.1.0";

fn command(dir: &std::path::Path, server: &MockServer) -> tokio::process::Command {
    let config = dir.join("config.toml");
    std::fs::write(
        &config,
        format!("[connection]\napi_base_url = {:?}\n", server.uri()),
    )
    .unwrap();
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_slack-cli"));
    command
        .current_dir(dir)
        .env("HOME", dir)
        .env("APPDATA", dir)
        .env("XDG_CONFIG_HOME", dir)
        .env("SLACK_USER_TOKEN", "xoxp-test")
        .env_remove("SLACK_BOT_TOKEN")
        .env_remove("SLACK_APP_TOKEN")
        .env_remove("SLACK_PROFILE")
        .env("TZ", EASTERN)
        .arg("--config")
        .arg(config)
        .arg("--data-dir")
        .arg(dir.join("cache"));
    command
}

#[tokio::test]
async fn a_message_date_is_the_local_time_with_its_offset_under_json() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    Mock::given(path("/conversations.history"))
        .and(query_param("channel", "C00000001"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [
                // 2026-12-02T00:08:41Z, the previous evening in Eastern Standard Time.
                {"type": "message", "user": "U00000001", "text": "winter", "ts": "1796170121.224619"},
                // 2026-07-01T03:30:00Z, the previous evening in Eastern Daylight Time.
                {"type": "message", "user": "U00000001", "text": "summer", "ts": "1782876600.000100"},
            ],
            "has_more": false,
        })))
        .mount(&server)
        .await;

    let json = command(dir.path(), &server)
        .args(["messages", "C00000001", "--expand", "date", "--json"])
        .output()
        .await
        .unwrap();
    assert!(json.status.success(), "{json:?}");
    let page: Value = serde_json::from_slice(&json.stdout).unwrap();
    let dates: Vec<(&str, &str)> = page["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| {
            (
                message["text"].as_str().unwrap(),
                message["date"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        dates,
        [
            ("winter", "2026-12-01T19:08:41-05:00"),
            ("summer", "2026-06-30T23:30:00-04:00"),
        ]
    );

    let text = command(dir.path(), &server)
        .args(["messages", "C00000001", "--expand", "date"])
        .output()
        .await
        .unwrap();
    assert!(text.status.success(), "{text:?}");
    let stdout = String::from_utf8(text.stdout).unwrap();
    assert!(
        stdout.contains("[2026-12-01 19:08:41] U00000001: winter"),
        "{stdout}"
    );
    assert!(
        stdout.contains("[2026-06-30 23:30:00] U00000001: summer"),
        "{stdout}"
    );
}
