mod commands;

use anyhow::{Context, Result};
use clap::Parser;
use jiff::{civil, tz::TimeZone};
use serde_json::Value;
use slack_cli::{
    auth::{self, AuthError, AuthLoadOptions, Authenticator, EnvOverrides},
    cache::{self, CacheStatus},
    cli::{CacheAction, Cli, Command, ConfigAction, MessageContent, RefreshTarget, SelfAction},
    config, errln, format, outln,
    paths::AppPaths,
    slack,
    slack::{ConversationType, MessageMetadata, MessagePayload, SlackApiError},
    update,
};
use std::io::{IsTerminal, Read};
use std::process::ExitCode;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

/// The stack a command runs on. Linux and macOS give the main thread 8 MiB
/// and Windows gives it 1 MiB, less than a debug build needs to parse the
/// command line, so every platform runs the command on a thread of this size.
const COMMAND_STACK_SIZE: usize = 8 * 1024 * 1024;

fn main() -> ExitCode {
    // Before anything reads the environment: clap binds `--profile` and
    // `--client-id` to env vars at parse time, and the log filter reads
    // RUST_LOG. Writing it is sound only while no other thread exists.
    dotenvy::dotenv().ok();

    std::thread::Builder::new()
        .name("slack-cli".to_owned())
        .stack_size(COMMAND_STACK_SIZE)
        .spawn(cli_main)
        .expect("the operating system refused to start the command thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

#[tokio::main]
async fn cli_main() -> ExitCode {
    let cli = Cli::parse();

    let default_level = if cli.verbose {
        LevelFilter::DEBUG
    } else {
        LevelFilter::WARN
    };
    // Diagnostics follow the output mode. Under `--json` every stderr line is
    // a JSON object, so the stream that carries the error envelope parses as
    // a whole; text is colored only for a person at a terminal. Nothing
    // reaches stderr around the subscriber: an invalid RUST_LOG is reported
    // through it, and a record it cannot write is dropped like `errln!`'s
    // rather than retried with `eprintln!`, which panics on a closed pipe.
    let filter = EnvFilter::builder().with_default_directive(default_level.into());
    let (filter, rejected_filter) = match filter.from_env() {
        Ok(from_env) => (from_env, None),
        Err(err) => (filter.parse_lossy(""), Some(err)),
    };
    let logs = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(false)
        .log_internal_errors(false);
    if cli.json {
        logs.json().init();
    } else {
        logs.compact().with_ansi(colors_on_stderr()).init();
    }
    if let Some(err) = rejected_filter {
        tracing::warn!(%err, "ignoring RUST_LOG");
    }

    let as_json = cli.json;
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if matches!(err.downcast_ref(), Some(format::OutputError::Closed)) => {
            ExitCode::SUCCESS
        }
        Err(err) => {
            let (code, exit) = classify_error(&err);
            if as_json {
                errln!(
                    "{}",
                    serde_json::json!({ "error": { "code": code, "message": format!("{err:#}") } })
                );
            } else {
                errln!("Error: {err:?}");
            }
            ExitCode::from(exit)
        }
    }
}

/// Colors are for a person at a terminal: a pipe, a file or a service
/// manager's log gets plain text, and `NO_COLOR` turns them off everywhere.
fn colors_on_stderr() -> bool {
    std::io::stderr().is_terminal()
        && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
}

async fn run(cli: Cli) -> Result<()> {
    let paths = AppPaths::resolve()?;
    // `config path` and `config edit` are how a rejected config gets repaired,
    // so neither may depend on it loading.
    if let Command::Config { action } = &cli.command
        && let Some(outcome) =
            handle_unloadable_config(action, cli.config.clone(), &paths, cli.json)
    {
        return outcome;
    }

    let config = config::Config::load(&paths, cli.config.clone(), cli.data_dir.clone())?;

    if let Command::Config { action } = &cli.command {
        return handle_config_action(action, cli.json, &paths, &config);
    }

    // Neither an auth store nor a cache is involved in replacing the binary.
    if let Command::SelfCmd { action } = &cli.command {
        return handle_self_action(action, cli.json).await;
    }

    let authenticator = Arc::new(
        Authenticator::load(AuthLoadOptions {
            store_path: paths.auth_store(),
            api_base_url: config.connection.api_base_url.clone(),
            overrides: EnvOverrides::capture(),
            explicit_profile: cli.profile.clone(),
        })
        .await?,
    );

    if let Command::Auth { action } = cli.command {
        let cache_dir = config.cache_dir(&paths);
        return auth::cli_handler::handle(
            action,
            cli.profile.clone(),
            config,
            &cache_dir,
            authenticator,
            cli.json,
        )
        .await;
    }

    let slack = Arc::new(slack::SlackClient::new(
        config.clone(),
        authenticator.clone(),
    )?);

    // Before the cache: nothing here resolves a name, and a daemon that runs
    // for days has no business holding a connection pool it never reads.
    if matches!(
        cli.command,
        Command::Watch | Command::Daemon { .. } | Command::Events { .. }
    ) {
        let owner = slack_cli::events::owner::EventOwner::resolve(
            &authenticator,
            &slack,
            &config.events_dir(&paths),
            &config.connection.api_base_url,
            cli.profile.as_deref(),
        )
        .await?;
        return commands::events::handle(cli, config, &paths, owner, slack).await;
    }

    let namespace = authenticator.cache_namespace().await?;
    let cache_dir = config.cache_dir(&paths).join(namespace);
    tokio::fs::create_dir_all(&cache_dir).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&cache_dir, std::fs::Permissions::from_mode(0o700)).await?;
    }
    let db_path = cache_dir.join("slack.db");
    let cache = Arc::new(cache::SqliteCache::new(&db_path).await?);
    let cache_config = config.cache.clone();
    let cache_status = cache
        .execute(move |cache| {
            cache.get_cache_status(
                cache_config.ttl_users_hours,
                cache_config.ttl_channels_hours,
                cache_config.refresh_threshold_percent,
            )
        })
        .await?;

    match cli.command {
        Command::Users {
            query,
            id,
            limit,
            expand,
        } => {
            ensure_users_cache(&slack, &cache, cli.json).await?;
            let users = cache
                .execute(move |cache| {
                    if let Some(ids) = id {
                        cache.get_users_by_ids(&ids)
                    } else {
                        cache.search_users(query.as_deref().unwrap_or(""), limit, false)
                    }
                })
                .await?;
            let fields = merge_fields(&config.output.users_fields, expand.as_deref());
            format::print_users(&users, &fields, cli.json)?;
        }

        Command::Channels {
            query,
            id,
            limit,
            expand,
        } => {
            ensure_channels_cache(&slack, &cache, cli.json).await?;
            let channels = cache
                .execute(move |cache| {
                    if let Some(ids) = id {
                        cache.get_channels_by_ids(&ids)
                    } else {
                        cache.search_channels(query.as_deref().unwrap_or(""), limit)
                    }
                })
                .await?;
            let fields = merge_fields(&config.output.channels_fields, expand.as_deref());
            format::print_channels(&channels, &fields, cli.json)?;
        }

        Command::Send {
            channel,
            content,
            thread,
        } => {
            let payload = build_payload(content)?;
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let result = slack.messages.send(&id, payload, thread.as_deref()).await?;

            format::print_sent(&result, cli.json)?;
        }

        Command::Update {
            channel,
            ts,
            content,
        } => {
            let payload = build_payload(content)?;
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let result = slack.messages.update(&id, &ts, payload).await?;

            if cli.json {
                format::print_json(&result)?;
            } else {
                outln!("✓ Updated: {}", result.ts)?;
            }
        }

        Command::Delete { channel, ts } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let result = slack.messages.delete(&id, &ts).await?;

            if cli.json {
                format::print_json(&result)?;
            } else {
                outln!("✓ Deleted: {}", result.ts)?;
            }
        }

        Command::Schedule {
            channel,
            at,
            content,
            thread,
        } => {
            let payload = build_payload(content)?;
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let scheduled = slack
                .messages
                .schedule(&id, at, payload, thread.as_deref())
                .await?;
            format::print_schedule(&scheduled, cli.json)?;
        }

        Command::Unschedule {
            channel,
            scheduled_message_id,
        } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            slack
                .messages
                .delete_scheduled(&id, &scheduled_message_id)
                .await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "ok": true }))?;
            } else {
                outln!("✓ Unscheduled message")?;
            }
        }

        Command::Scheduled { channel } => {
            let channel = match channel {
                Some(input) => Some(resolve_channel(&input, &slack, &cache, cli.json).await?),
                None => None,
            };
            let messages = slack.messages.scheduled(channel.as_deref()).await?;
            format::print_scheduled(&messages, cli.json)?;
        }

        Command::Upload {
            channel,
            path,
            title,
            comment,
            thread,
            alt_text,
        } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let file = slack
                .files
                .upload(
                    &id,
                    &path,
                    slack::UploadOptions {
                        title,
                        initial_comment: comment,
                        thread_ts: thread,
                        alt_txt: alt_text,
                    },
                )
                .await?;

            if cli.json {
                format::print_json(&file)?;
            } else {
                outln!(
                    "✓ Uploaded {} (id: {})",
                    file.title.as_deref().unwrap_or(&path.display().to_string()),
                    file.id
                )?;
            }
        }

        Command::Download { file, output } => {
            let saved = slack.files.download(&file, output.as_deref()).await?;
            if cli.json {
                format::print_json(&saved)?;
            } else {
                outln!("✓ Saved {}", saved.path.display())?;
            }
        }

        Command::Permalink { channel, ts } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let link = slack.messages.permalink(&id, &ts).await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "permalink": link }))?;
            } else {
                outln!("{}", link)?;
            }
        }

        Command::Messages {
            channel,
            limit,
            cursor,
            oldest,
            latest,
            exclude_bots,
            expand,
        } => {
            let oldest_ts = oldest.map(|o| parse_timestamp(&o)).transpose()?;
            let latest_ts = latest.map(|l| parse_timestamp(&l)).transpose()?;
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;

            let (mut messages, next_cursor) = slack
                .messages
                .history(
                    &id,
                    limit,
                    cursor.as_deref(),
                    oldest_ts.as_deref(),
                    latest_ts.as_deref(),
                )
                .await?;

            if exclude_bots {
                messages.retain(|m| m.bot_id.is_none());
            }

            let fields = merge_fields(&config.output.messages_fields, expand.as_deref());
            format::print_message_page(
                &messages,
                next_cursor.as_deref(),
                cli.json,
                &fields,
                Some(&cache),
            )?;
        }

        Command::Thread {
            channel,
            ts,
            limit,
            cursor,
            exclude_bots,
            expand,
        } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let (mut messages, next_cursor) = slack
                .messages
                .replies(&id, &ts, limit, cursor.as_deref())
                .await?;
            if exclude_bots {
                messages.retain(|m| m.bot_id.is_none());
            }
            let fields = merge_fields(&config.output.messages_fields, expand.as_deref());
            format::print_message_page(
                &messages,
                next_cursor.as_deref(),
                cli.json,
                &fields,
                Some(&cache),
            )?;
        }

        Command::Dm { users } => {
            let channel = slack.channels.open(&users).await?;
            if cli.json {
                format::print_json(&serde_json::json!({ "channel": channel }))?;
            } else {
                outln!("{channel}")?;
            }
        }

        Command::Members { channel } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let members = slack.channels.members(&id).await?;
            format::print_members(&members, &cache, cli.json)?;
        }

        Command::Search {
            query,
            capabilities,
            limit,
            channel_types,
            content_types,
            channel,
            before,
            after,
            include_context_messages,
            include_message_blocks,
            include_bots,
            include_deleted_users,
            modifiers,
            include_archived_channels,
            disable_semantic_search,
            sort,
            sort_dir,
        } => {
            if capabilities {
                let capabilities = slack.search.info().await?;
                format::print_search_capabilities(&capabilities, cli.json)?;
                return Ok(());
            }

            let query = query.context("a search query is required")?;
            let before = before.as_deref().map(parse_unix_seconds).transpose()?;
            let after = after.as_deref().map(parse_unix_seconds).transpose()?;
            let channel = match channel {
                Some(input) => Some(resolve_channel(&input, &slack, &cache, cli.json).await?),
                None => None,
            };

            let options = slack::SearchOptions {
                limit,
                channel_types,
                content_types,
                channel,
                include_archived_channels,
                before,
                after,
                include_bots,
                include_deleted_users,
                modifiers,
                disable_semantic_search,
                sort,
                sort_dir,
                include_context_messages,
                include_message_blocks: cli.json,
                highlight: !cli.json,
            };
            let results = slack.search.context(&query, &options).await?;

            format::print_search_results(results, cli.json, include_message_blocks)?;
        }

        Command::React { channel, ts, emoji } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            slack.reactions.add(&id, &ts, &emoji).await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "ok": true }))?;
            } else {
                outln!("✓ Added :{}: reaction", emoji.trim_matches(':'))?;
            }
        }

        Command::Unreact { channel, ts, emoji } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            slack.reactions.remove(&id, &ts, &emoji).await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "ok": true }))?;
            } else {
                outln!("✓ Removed :{}: reaction", emoji.trim_matches(':'))?;
            }
        }

        Command::Reactions { channel, ts } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let reactions = slack.reactions.get(&id, &ts).await?;
            format::print_reactions(&reactions, cli.json)?;
        }

        Command::Emoji { query } => {
            let emoji = if let Some(q) = query {
                slack.emoji.search(&q).await?
            } else {
                slack.emoji.list().await?
            };
            format::print_emoji(&emoji, cli.json)?;
        }

        Command::Pin { channel, ts } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            slack.pins.add(&id, &ts).await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "ok": true }))?;
            } else {
                outln!("✓ Pinned message")?;
            }
        }

        Command::Unpin { channel, ts } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            slack.pins.remove(&id, &ts).await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "ok": true }))?;
            } else {
                outln!("✓ Unpinned message")?;
            }
        }

        Command::Pins { channel } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let pins = slack.pins.list(&id).await?;
            format::print_pins(&pins, cli.json)?;
        }

        Command::Bookmark {
            channel,
            title,
            url,
            emoji,
        } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let bookmark = slack
                .bookmarks
                .add(&id, &title, &url, emoji.as_deref())
                .await?;

            if cli.json {
                format::print_json(&bookmark)?;
            } else {
                outln!("✓ Added bookmark: {} (id: {})", bookmark.title, bookmark.id)?;
            }
        }

        Command::Unbookmark {
            channel,
            bookmark_id,
        } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            slack.bookmarks.remove(&id, &bookmark_id).await?;

            if cli.json {
                format::print_json(&serde_json::json!({ "ok": true }))?;
            } else {
                outln!("✓ Removed bookmark")?;
            }
        }

        Command::Bookmarks { channel } => {
            let id = resolve_channel(&channel, &slack, &cache, cli.json).await?;
            let bookmarks = slack.bookmarks.list(&id).await?;
            format::print_bookmarks(&bookmarks, cli.json)?;
        }

        Command::Cache { action } => match action {
            CacheAction::Refresh { target } => {
                refresh_cache(&slack, &cache, target, cli.json).await?;
            }

            CacheAction::Stats => {
                let (users, channels) = cache.execute(|cache| cache.get_counts()).await?;
                if cli.json {
                    format::print_json(
                        &serde_json::json!({ "users": users, "channels": channels }),
                    )?;
                } else {
                    outln!("Users: {}, Channels: {}", users, channels)?;
                }
            }

            CacheAction::Path => {
                format::print_path(&db_path, cli.json)?;
            }
        },

        Command::Auth { .. }
        | Command::Config { .. }
        | Command::SelfCmd { .. }
        | Command::Watch
        | Command::Daemon { .. }
        | Command::Events { .. } => {
            unreachable!("handled before the cache is opened")
        }
    }

    if cache_status == CacheStatus::NeedsRefresh && !cli.json {
        errln!("Cache is stale. Run `slack-cli cache refresh` to update local lookup data.");
    }

    Ok(())
}

/// Slack Web API error codes that mean the token, not the request, is the
/// problem (Slack's documented common errors shared across methods). They
/// exit with code 3 so a caller knows to re-authenticate instead of retrying.
const AUTH_ERROR_CODES: &[&str] = &[
    "not_authed",
    "invalid_auth",
    "account_inactive",
    "token_revoked",
    "token_expired",
    "no_permission",
    "missing_scope",
    "not_allowed_token_type",
    "ekm_access_denied",
];

/// Machine identity of a failure: the `code` for the `--json` error envelope
/// and the process exit code. Exit codes encode the coarse classes a caller
/// branches on — 0 ok, 1 generic, 2 usage (clap), 3 auth, 4 rate limit — while
/// `code` keeps Slack's own error vocabulary for API failures.
fn classify_error(err: &anyhow::Error) -> (String, u8) {
    if let Some(api) = err.downcast_ref::<SlackApiError>() {
        return match api {
            SlackApiError::Api { code, .. } if code == "ratelimited" => (code.clone(), 4),
            SlackApiError::Api { code, .. } if AUTH_ERROR_CODES.contains(&code.as_str()) => {
                (code.clone(), 3)
            }
            SlackApiError::Api { code, .. } => (code.clone(), 1),
            SlackApiError::RateLimitExhausted { .. } => ("rate_limited".to_string(), 4),
            SlackApiError::Http { .. } => ("http_error".to_string(), 1),
            SlackApiError::Transport { .. } => ("network_error".to_string(), 1),
        };
    }

    if matches!(
        err.downcast_ref::<AuthError>(),
        Some(AuthError::ProfileNameConflict { .. })
    ) {
        return ("error".to_string(), 1);
    }
    if err.downcast_ref::<AuthError>().is_some() {
        return ("auth_error".to_string(), 3);
    }

    ("error".to_string(), 1)
}

async fn handle_self_action(action: &SelfAction, as_json: bool) -> Result<()> {
    let SelfAction::Update {
        version,
        check,
        force,
        yes,
    } = action;

    let outcome = update::run(update::UpdateRequest {
        version: version.clone(),
        check: *check,
        force: *force,
        assume_yes: *yes,
        // A `--json` caller is a program: it confirms with `--yes` rather than
        // being left waiting at a prompt it cannot see.
        may_prompt: !as_json,
        api_base: None,
        binary: None,
        cosign: None,
    })
    .await?;

    format::print_update_outcome(&outcome, as_json)?;
    Ok(())
}

/// The config actions that must run while the file itself is unusable: `path`
/// says where it is, `edit` opens it. `None` for the action that needs the
/// config to have loaded.
fn handle_unloadable_config(
    action: &ConfigAction,
    config_path: Option<std::path::PathBuf>,
    paths: &AppPaths,
    as_json: bool,
) -> Option<Result<()>> {
    match action {
        ConfigAction::Path => {
            let path = config_path.unwrap_or_else(|| paths.config_file());
            Some(format::print_path(&path, as_json).map_err(Into::into))
        }
        ConfigAction::Edit => Some(config::Config::edit(paths, config_path)),
        ConfigAction::Show => None,
    }
}

fn handle_config_action(
    action: &ConfigAction,
    as_json: bool,
    paths: &AppPaths,
    config: &config::Config,
) -> Result<()> {
    match action {
        ConfigAction::Show => config.show(paths, as_json),
        ConfigAction::Path | ConfigAction::Edit => {
            unreachable!("handled before the config is loaded")
        }
    }
}

fn merge_fields<F: Copy + PartialEq>(defaults: &[F], expand: Option<&[F]>) -> Vec<F> {
    let mut fields = defaults.to_vec();
    for &field in expand.unwrap_or_default() {
        if !fields.contains(&field) {
            fields.push(field);
        }
    }
    fields
}

async fn resolve_channel(
    input: &str,
    slack: &slack::SlackClient,
    cache: &cache::SqliteCache,
    json: bool,
) -> Result<String> {
    if slack::is_conversation_id(input) || slack::is_user_id(input) {
        return Ok(input.to_string());
    }

    let name = input.trim_start_matches('#').trim_start_matches('@');
    let query = name.to_owned();
    let mut channels = cache
        .execute(move |cache| cache.search_channels(&query, 2))
        .await?;

    let mut fetched_now = None;
    if channels.is_empty() {
        fetched_now = ensure_channels_cache(slack, cache, json).await?;
        if fetched_now.is_some() {
            let query = name.to_owned();
            channels = cache
                .execute(move |cache| cache.search_channels(&query, 2))
                .await?;
        }
    }

    let name_matches: Vec<&slack::SlackChannel> = channels
        .iter()
        .filter(|c| {
            c.name
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .collect();

    match name_matches.as_slice() {
        [channel] => Ok(channel.id.clone()),
        [] => {
            let query = name.to_owned();
            let archived = cache
                .execute(move |cache| cache.archived_channel_ids(&query))
                .await?;
            if archived.is_empty() {
                Err(channel_not_found(input, fetched_now.as_deref()))
            } else {
                anyhow::bail!(
                    "Channel is archived: {input}. Names resolve to active channels only; use \
                     its ID: {}.",
                    archived.join(", ")
                )
            }
        }
        _ => anyhow::bail!(
            "Channel name is ambiguous: {}. Use a channel ID from `slack-cli channels`.",
            input
        ),
    }
}

/// What to do about a name the directory does not hold. A directory fetched
/// during this command is current, so refreshing it again cannot help; what
/// it lacks is what the token may not list.
fn channel_not_found(input: &str, fetched_now: Option<&[ConversationType]>) -> anyhow::Error {
    match fetched_now {
        Some([]) => anyhow::anyhow!(
            "Channel not found: {input}. The channel list was fetched just now; \
             use an exact channel name or a channel ID."
        ),
        Some(unreadable) => anyhow::anyhow!(
            "Channel not found: {input}. The channel list was fetched just now without {}; \
             use an exact channel name or a channel ID.",
            unreadable
                .iter()
                .map(|kind| unreadable_note(*kind))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => anyhow::anyhow!(
            "Channel not found in the local cache: {input}. Use an exact channel name or a \
             channel ID; `slack-cli cache refresh channels` fetches channels created since the \
             last refresh and reports conversation types this token may not list."
        ),
    }
}

async fn ensure_users_cache(
    slack: &slack::SlackClient,
    cache: &cache::SqliteCache,
    json: bool,
) -> Result<()> {
    if !cache.execute(|cache| cache.has_users_snapshot()).await? {
        if !json {
            errln!("Fetching users...");
        }
        let users = slack.users.list().await?;
        cache.save_users(users).await?;
    }
    Ok(())
}

/// Fetches the channel directory when no snapshot exists, returning the
/// conversation types Slack refused; `None` when a snapshot was already there.
async fn ensure_channels_cache(
    slack: &slack::SlackClient,
    cache: &cache::SqliteCache,
    json: bool,
) -> Result<Option<Vec<ConversationType>>> {
    if cache.execute(|cache| cache.has_channels_snapshot()).await? {
        return Ok(None);
    }
    if !json {
        errln!("Fetching channels...");
    }
    let directory = slack.channels.list().await?;
    cache.save_channels(directory.channels).await?;
    if !json {
        report_unreadable(&directory.unreadable);
    }
    Ok(Some(directory.unreadable))
}

fn unreadable_note(kind: ConversationType) -> String {
    format!(
        "{} conversations (the token lacks {})",
        kind.as_api_str(),
        kind.read_scope()
    )
}

fn report_unreadable(unreadable: &[ConversationType]) {
    for kind in unreadable {
        errln!("Skipped {}", unreadable_note(*kind));
    }
}

fn parse_unix_seconds(input: &str) -> Result<i64> {
    let invalid_timestamp = || {
        anyhow::anyhow!(
            "Invalid Unix timestamp: {input} (expected finite seconds within the signed 64-bit range)"
        )
    };
    if let Ok(secs) = input.parse::<i128>() {
        return i64::try_from(secs).map_err(|_| invalid_timestamp());
    }
    if let Ok(secs) = input.parse::<f64>() {
        if !secs.is_finite() || secs < i64::MIN as f64 || secs >= -(i64::MIN as f64) {
            return Err(invalid_timestamp());
        }
        return Ok(secs as i64);
    }

    let date = civil::Date::strptime("%Y-%m-%d", input).map_err(|_| {
        anyhow::anyhow!(
            "Invalid date format: {} (expected Unix timestamp or YYYY-MM-DD)",
            input
        )
    })?;
    let midnight = date
        .to_zoned_datetime(TimeZone::system())
        .map_err(|err| anyhow::anyhow!("Invalid date: {input} ({err})"))?;
    Ok(midnight.timestamp().as_second())
}

fn parse_timestamp(input: &str) -> Result<String> {
    let seconds = parse_unix_seconds(input)?;
    if input.parse::<f64>().is_ok() {
        return Ok(input.to_string());
    }
    Ok(seconds.to_string())
}

fn build_payload(content: MessageContent) -> Result<MessagePayload> {
    let MessageContent {
        text,
        markdown_text,
        blocks,
        attachments,
        metadata,
    } = content;

    let stdin_sources = [
        ("blocks", blocks.as_deref()),
        ("attachments", attachments.as_deref()),
        ("metadata", metadata.as_deref()),
    ]
    .into_iter()
    .filter(|(_, src)| matches!(*src, Some("-")))
    .map(|(label, _)| label)
    .collect::<Vec<_>>();

    if stdin_sources.len() > 1 {
        anyhow::bail!(
            "only one flag may read from stdin per invocation; got: {}",
            stdin_sources.join(", ")
        );
    }

    let blocks = blocks.as_deref().map(parse_blocks_source).transpose()?;
    let attachments = attachments
        .as_deref()
        .map(parse_attachments_source)
        .transpose()?;
    let metadata = metadata.as_deref().map(parse_metadata_source).transpose()?;

    Ok(MessagePayload {
        text,
        markdown_text,
        blocks,
        attachments,
        metadata,
    })
}

fn parse_blocks_source(source: &str) -> Result<Vec<Value>> {
    match read_json_source("blocks", source)? {
        Value::Array(arr) => Ok(arr),
        _ => anyhow::bail!("--blocks must be a JSON array"),
    }
}

fn parse_attachments_source(source: &str) -> Result<Vec<Value>> {
    match read_json_source("attachments", source)? {
        Value::Array(arr) => Ok(arr),
        _ => anyhow::bail!("--attachments must be a JSON array"),
    }
}

fn parse_metadata_source(source: &str) -> Result<MessageMetadata> {
    let value = read_json_source("metadata", source)?;
    let obj = value.as_object().ok_or_else(|| {
        anyhow::anyhow!("--metadata must be a JSON object {{event_type, event_payload}}")
    })?;

    let event_type = obj
        .get("event_type")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("--metadata.event_type must be a non-empty string"))?
        .to_string();

    let event_payload = obj
        .get("event_payload")
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("--metadata.event_payload is required"))?;
    if !event_payload.is_object() {
        anyhow::bail!("--metadata.event_payload must be a JSON object");
    }

    Ok(MessageMetadata {
        event_type,
        event_payload,
    })
}

fn read_json_source(label: &str, source: &str) -> Result<Value> {
    let body = if source == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .with_context(|| format!("--{label}: failed to read from stdin"))?;
        buf
    } else if let Some(path) = source.strip_prefix('@') {
        std::fs::read_to_string(path)
            .with_context(|| format!("--{label}: failed to read {path}"))?
    } else {
        source.to_string()
    };

    serde_json::from_str(&body).with_context(|| format!("--{label}: invalid JSON"))
}

async fn refresh_cache(
    slack: &slack::SlackClient,
    cache: &cache::SqliteCache,
    target: RefreshTarget,
    json: bool,
) -> Result<()> {
    match target {
        RefreshTarget::Users | RefreshTarget::All => {
            if !json {
                errln!("Fetching users...");
            }
            let users = slack.users.list().await?;
            cache.save_users(users).await?;
        }
        _ => {}
    }

    let mut unreadable = Vec::new();
    match target {
        RefreshTarget::Channels | RefreshTarget::All => {
            if !json {
                errln!("Fetching channels...");
            }
            let directory = slack.channels.list().await?;
            cache.save_channels(directory.channels).await?;
            unreadable = directory.unreadable;
            if !json {
                report_unreadable(&unreadable);
            }
        }
        _ => {}
    }

    if json {
        let unreadable: Vec<Value> = unreadable
            .iter()
            .map(
                |kind| serde_json::json!({ "type": kind.as_api_str(), "scope": kind.read_scope() }),
            )
            .collect();
        format::print_json(&serde_json::json!({ "ok": true, "unreadable": unreadable }))?;
    } else {
        outln!("✓ Cache refreshed")?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn date_filters_reject_non_finite_and_out_of_range_timestamps() {
        for input in [
            "NaN",
            "inf",
            "-inf",
            "1e100",
            "9223372036854775808",
            "-9223372036854775809",
        ] {
            assert!(parse_unix_seconds(input).is_err(), "{input}");
            assert!(parse_timestamp(input).is_err(), "{input}");
        }
    }

    #[test]
    fn date_filters_preserve_message_precision_and_convert_search_seconds() {
        assert_eq!(
            parse_timestamp("1792200000.000001").unwrap(),
            "1792200000.000001"
        );
        assert_eq!(parse_unix_seconds("1792200000.999999").unwrap(), 1792200000);
        assert_eq!(parse_unix_seconds("0").unwrap(), 0);
        assert_eq!(parse_unix_seconds("-1.5").unwrap(), -1);
        for bound in [i64::MIN, i64::MAX] {
            assert_eq!(parse_unix_seconds(&bound.to_string()).unwrap(), bound);
            assert_eq!(
                parse_timestamp(&bound.to_string()).unwrap(),
                bound.to_string()
            );
        }
        assert_eq!(
            parse_timestamp("2026-10-17").unwrap(),
            parse_unix_seconds("2026-10-17").unwrap().to_string()
        );
        assert!(parse_timestamp("2026-02-30").is_err());
    }

    #[test]
    fn classify_error_keeps_slack_code_for_generic_api_errors() {
        let err = anyhow::Error::from(SlackApiError::Api {
            code: "channel_not_found".to_string(),
            method: "conversations.history".into(),
            required: Vec::new(),
        });
        assert_eq!(classify_error(&err), ("channel_not_found".to_string(), 1));
    }

    #[test]
    fn classify_error_maps_slack_auth_codes_to_exit_3() {
        let err = anyhow::Error::from(SlackApiError::Api {
            code: "invalid_auth".to_string(),
            method: "conversations.history".into(),
            required: Vec::new(),
        });
        assert_eq!(classify_error(&err), ("invalid_auth".to_string(), 3));
    }

    #[test]
    fn classify_error_maps_rate_limits_to_exit_4() {
        let exhausted = anyhow::Error::from(SlackApiError::RateLimitExhausted {
            method: "conversations.history".to_string(),
            attempts: 3,
        });
        assert_eq!(classify_error(&exhausted), ("rate_limited".to_string(), 4));

        let in_body = anyhow::Error::from(SlackApiError::Api {
            code: "ratelimited".to_string(),
            method: "conversations.history".into(),
            required: Vec::new(),
        });
        assert_eq!(classify_error(&in_body), ("ratelimited".to_string(), 4));
    }

    #[test]
    fn classify_error_survives_context_wrapping() {
        let err = anyhow::Error::from(SlackApiError::Api {
            code: "invalid_auth".to_string(),
            method: "conversations.history".into(),
            required: Vec::new(),
        })
        .context("sending message");
        assert_eq!(classify_error(&err).1, 3);
    }

    #[test]
    fn classify_error_maps_auth_errors_to_exit_3() {
        let err = anyhow::Error::from(AuthError::NotConfigured);
        assert_eq!(classify_error(&err), ("auth_error".to_string(), 3));
    }

    #[test]
    fn classify_error_defaults_to_generic() {
        let err = anyhow::anyhow!("boom");
        assert_eq!(classify_error(&err), ("error".to_string(), 1));
    }

    #[test]
    fn build_payload_rejects_two_stdin_sources() {
        let err = build_payload(MessageContent {
            text: None,
            markdown_text: None,
            blocks: Some("-".into()),
            attachments: Some("-".into()),
            metadata: None,
        })
        .unwrap_err();
        assert!(err.to_string().contains("only one flag"));
    }

    #[test]
    fn parse_blocks_inline_array_succeeds() {
        let blocks = parse_blocks_source(r#"[{"type":"section"}]"#).unwrap();
        assert_eq!(blocks[0]["type"], json!("section"));
    }

    #[test]
    fn parse_blocks_rejects_object_root() {
        let err = parse_blocks_source(r#"{"type":"section"}"#).unwrap_err();
        assert!(err.to_string().contains("must be a JSON array"));
    }

    #[test]
    fn parse_blocks_rejects_invalid_json() {
        let err = parse_blocks_source("not json").unwrap_err();
        assert!(err.to_string().contains("invalid JSON"));
    }

    #[test]
    fn parse_metadata_inline_object_succeeds() {
        let metadata = parse_metadata_source(
            r#"{"event_type":"deploy_done","event_payload":{"version":"1.2.3"}}"#,
        )
        .unwrap();
        assert_eq!(metadata.event_type, "deploy_done");
        assert_eq!(metadata.event_payload["version"], json!("1.2.3"));
    }

    #[test]
    fn parse_metadata_rejects_array_root() {
        let err = parse_metadata_source("[]").unwrap_err();
        assert!(err.to_string().contains("must be a JSON object"));
    }

    #[test]
    fn parse_metadata_rejects_missing_event_type() {
        let err = parse_metadata_source(r#"{"event_payload":{}}"#).unwrap_err();
        assert!(err.to_string().contains("event_type"));
    }

    #[test]
    fn parse_metadata_rejects_missing_event_payload() {
        let err = parse_metadata_source(r#"{"event_type":"x"}"#).unwrap_err();
        assert!(err.to_string().contains("event_payload"));
    }

    #[test]
    fn parse_metadata_rejects_non_object_event_payload() {
        let err =
            parse_metadata_source(r#"{"event_type":"x","event_payload":"oops"}"#).unwrap_err();
        assert!(err.to_string().contains("event_payload"));
    }

    #[test]
    fn read_json_source_reads_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blocks.json");
        std::fs::write(&path, r#"[{"type":"section"}]"#).unwrap();
        let arg = format!("@{}", path.display());
        let value = read_json_source("blocks", &arg).unwrap();
        assert!(value.is_array());
    }

    #[test]
    fn read_json_source_missing_file_errors() {
        let err = read_json_source("blocks", "@/definitely/missing/path.json").unwrap_err();
        assert!(err.to_string().contains("failed to read"));
    }
}
