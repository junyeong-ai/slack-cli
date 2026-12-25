# Slack CLI

[![CI](https://github.com/junyeong-ai/slack-cli/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/junyeong-ai/slack-cli/actions/workflows/ci.yml?query=branch%3Amain)
[![Rust](https://img.shields.io/badge/rust-1.101.0%2B-orange?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![DeepWiki](https://img.shields.io/badge/DeepWiki-junyeong--ai%2Fslack--cli-blue.svg?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACwAAAAyCAYAAAAnWDnqAAAAAXNSR0IArs4c6QAAA05JREFUaEPtmUtyEzEQhtWTQyQLHNak2AB7ZnyXZMEjXMGeK/AIi+QuHrMnbChYY7MIh8g01fJoopFb0uhhEqqcbWTp06/uv1saEDv4O3n3dV60RfP947Mm9/SQc0ICFQgzfc4CYZoTPAswgSJCCUJUnAAoRHOAUOcATwbmVLWdGoH//PB8mnKqScAhsD0kYP3j/Yt5LPQe2KvcXmGvRHcDnpxfL2zOYJ1mFwrryWTz0advv1Ut4CJgf5uhDuDj5eUcAUoahrdY/56ebRWeraTjMt/00Sh3UDtjgHtQNHwcRGOC98BJEAEymycmYcWwOprTgcB6VZ5JK5TAJ+fXGLBm3FDAmn6oPPjR4rKCAoJCal2eAiQp2x0vxTPB3ALO2CRkwmDy5WohzBDwSEFKRwPbknEggCPB/imwrycgxX2NzoMCHhPkDwqYMr9tRcP5qNrMZHkVnOjRMWwLCcr8ohBVb1OMjxLwGCvjTikrsBOiA6fNyCrm8V1rP93iVPpwaE+gO0SsWmPiXB+jikdf6SizrT5qKasx5j8ABbHpFTx+vFXp9EnYQmLx02h1QTTrl6eDqxLnGjporxl3NL3agEvXdT0WmEost648sQOYAeJS9Q7bfUVoMGnjo4AZdUMQku50McDcMWcBPvr0SzbTAFDfvJqwLzgxwATnCgnp4wDl6Aa+Ax283gghmj+vj7feE2KBBRMW3FzOpLOADl0Isb5587h/U4gGvkt5v60Z1VLG8BhYjbzRwyQZemwAd6cCR5/XFWLYZRIMpX39AR0tjaGGiGzLVyhse5C9RKC6ai42ppWPKiBagOvaYk8lO7DajerabOZP46Lby5wKjw1HCRx7p9sVMOWGzb/vA1hwiWc6jm3MvQDTogQkiqIhJV0nBQBTU+3okKCFDy9WwferkHjtxib7t3xIUQtHxnIwtx4mpg26/HfwVNVDb4oI9RHmx5WGelRVlrtiw43zboCLaxv46AZeB3IlTkwouebTr1y2NjSpHz68WNFjHvupy3q8TFn3Hos2IAk4Ju5dCo8B3wP7VPr/FGaKiG+T+v+TQqIrOqMTL1VdWV1DdmcbO8KXBz6esmYWYKPwDL5b5FA1a0hwapHiom0r/cKaoqr+27/XcrS5UwSMbQAAAABJRU5ErkJggg==)](https://deepwiki.com/junyeong-ai/slack-cli)

> **English** | **[한국어](README.md)**

**A command-line tool for using Slack from your terminal and your AI agents.** Send messages, read conversations, search and receive real-time events without opening a browser.

```mermaid
flowchart BT
    slack["Slack"]
    cli["slack-cli commands"]
    daemon["slack-cli daemon<br/>(event log)"]
    user["You · AI agent"]

    slack <-->|"send · read · search"| cli
    cli <-->|"commands · JSON"| user
    slack -->|"mentions · thread replies"| daemon
    daemon -->|"events pull"| user
```

- **Output for agents** — `--json` prints single-line JSON, and exit codes and error JSON tell failures apart.
- **Claude Code skill included** — the installer adds the `slack-workspace` skill of the same version.
- **Real-time events** — pick up the mentions and thread replies the daemon collected, where you left off.
- **Fast name lookup** — user and channel names come from a local cache.

[Quick Start](#quick-start) · [Commands](#commands) · [Usage](#usage) · [Authentication](#authentication) · [Configuration](#configuration) · [Real-time Events](#real-time-events) · [Install and Update](#install-and-update) · [Troubleshooting](#troubleshooting)

## Quick Start

```bash
# 1. Install (macOS, Linux)
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/install.sh | bash

# 2. Log in: one of the two
slack-cli auth login --client-id <client-id>   # log in through the browser
slack-cli auth login --method static           # paste a token you already have

# 3. Use
slack-cli users "john"
slack-cli send "#general" -t "Hello!"
slack-cli search "why did the deploy date change?"
```

- No client ID yet? Follow [Prepare a Slack app](#prepare-a-slack-app) first.
- On Windows, see [Install and Update](#install-and-update).
- The first lookup by name downloads the user or channel list. In a large workspace this takes a few minutes.

## Commands

`slack-cli help <command>` shows the options. Any command takes `--json` (JSON output), `--profile <name>` (another profile for this run) and `-v` (debug logs). [Naming a channel](#naming-a-channel) lists what `<ch>` accepts.

### Messages

| Command | What it does |
|---|---|
| `send <ch>` | Sends a message. `--thread <ts>` replies in a thread |
| `update <ch> <ts>` | Edits a message |
| `delete <ch> <ts>` | Deletes a message |
| `schedule <ch> <at>` | Schedules a message. The time is `2026-10-25T09:00:00+09:00` or Unix seconds, at most 120 days ahead |
| `scheduled` | Lists messages scheduled with this token |
| `unschedule <ch> <id>` | Cancels a scheduled message (until 60 seconds before it posts) |
| `upload <ch> <path>` | Uploads a file and shares it in a channel |
| `download <file>` | Saves a shared file. `--output <path>` says where |
| `permalink <ch> <ts>` | Gets the link to a message |
| `dm <user>[,<user>…]` | Opens a DM or group DM (up to 8 people) and prints its channel ID |

### Reading and search

| Command | What it does |
|---|---|
| `messages <ch>` | Reads a channel's messages |
| `thread <ch> <ts>` | Reads a thread. `<ts>` can be any message in it |
| `search <query>` | Searches the whole workspace (needs a user token) |
| `search --capabilities` | Reports whether semantic search is available |
| `users <query>` | Finds users by name or email. By ID: `--id U1,U2` |
| `channels <query>` | Finds channels by name. By ID: `--id C1,C2` |
| `members <ch>` | Lists a channel's members |
| `emoji` | Lists custom emoji. `--query` filters them |

### Reactions, pins and bookmarks

| Add | Remove | List |
|---|---|---|
| `react <ch> <ts> <emoji>` | `unreact <ch> <ts> <emoji>` | `reactions <ch> <ts>` |
| `pin <ch> <ts>` | `unpin <ch> <ts>` | `pins <ch>` |
| `bookmark <ch> <title> <url>` | `unbookmark <ch> <id>` | `bookmarks <ch>` |

### Events

| Command | What it does |
|---|---|
| `watch` | Prints matching events as they happen. Stores nothing |
| `daemon run`, `daemon status`, `daemon stop` | Runs the daemon, shows its state, stops it |
| `events pull` | Reads events not yet acknowledged |
| `events ack --through <seq>` | Marks everything up to `<seq>` as handled |
| `events stats`, `events prune`, `events path` | Shows the log's state, applies retention now, shows its location |

### Management

| Command | What it does |
|---|---|
| `auth login`, `auth logout` | Logs in; logs out and revokes the token. The name cache of a login that ends is deleted |
| `auth status` | Shows when tokens expire. `--verify` asks Slack whether each one still works, and exits `3` when one is refused |
| `auth profiles`, `auth use <name>` | Lists stored profiles; switches the active one |
| `auth scopes` | Prints the scopes to register on your Slack app |
| `cache refresh`, `cache stats`, `cache path` | Downloads the name cache again; shows its state and location |
| `config show`, `config edit`, `config path` | Shows, edits and locates the configuration |
| `self update` | Replaces the CLI with the latest release. `--check` only reports |

## Usage

### Naming a channel

| Value | What it names |
|---|---|
| `#general`, `general` | The channel with exactly that name (case-insensitive) |
| `C…`, `G…`, `D…` | The conversation with that ID |
| `U…`, `W…` | The DM already open with that user. If there is none, open it with `dm` first |

### Writing messages

```bash
slack-cli send "#general" -t "Announcement"
slack-cli send "#general" --markdown-text "A **bold** announcement"
slack-cli send "#general" -b @blocks.json -t "Text for mobile notifications"
slack-cli send "#general" --thread 1234.5678 -t "Reply in a thread"
slack-cli upload "#general" ./report.pdf --comment "Weekly report"
```

| Body option | Format | Good to know |
|---|---|---|
| `-t`, `--text` | Slack mrkdwn | Over about 4,000 characters it may become several messages; it is cut at 40,000 |
| `--markdown-text` | Standard Markdown | At most 12,000 characters. Not with `-t` or `-b` |
| `-b`, `--blocks` | Block Kit JSON | A `-t` given with it is what mobile notifications and screen readers use |
| `-a`, `--attachments` | Attachments JSON (legacy) | Use `-b` for anything new |
| `-m`, `--metadata` | `{event_type, event_payload}` JSON | Goes with a body option. Not for `schedule` |

JSON options take `@file`, `-` (stdin, one per command) or a JSON string.

> [!WARNING]
> If the profile has no bot token, messages go out **under your own name**, with no bot badge.

> [!NOTE]
> When a text becomes several messages, `ts` in `send --json` is the last one and `split_message_timestamps` holds every `ts`. Delete or edit each of them.

### Reading messages

```bash
slack-cli messages "#general" --oldest 2026-12-01 --latest 2026-12-08   # 1 to 7 December
slack-cli messages "#general" --expand reactions,permalink --json
slack-cli messages "#general" --cursor <next_cursor> --json             # next page
slack-cli thread "#general" 1234.5678 --json
```

- **Pages** — 15 messages by default. `--json` prints `{messages, next_cursor}`; keep passing `--cursor` until `next_cursor` is `null`.
- **Thread order** — pages start from the latest replies. Collect them all, then sort by `ts`.
- **Dates** — `YYYY-MM-DD` means midnight in the system time zone, and the `--latest` time itself is excluded.
- **Fields** — the default output is small. `--expand` adds reactions, blocks, edits and more. Text output gains only `date` and `user_name`.
- **Empty `text`** — the message only shares a file. Pass the `id` in its `files` to `download` to get the contents.

### Search

```bash
slack-cli search "why did the deploy date change?"
slack-cli search "deploy" --channel "#release" --after 2026-12-01
slack-cli search "outage" --modifiers "from:@alice has:pin" --sort timestamp
```

- **Query** — a question or a sentence also finds messages with a similar meaning, in a workspace with AI search. A list of keywords finds messages that contain all of them.
- **Thread** — `thread_ts` in the `--json` output is the thread a message belongs to. A message outside any thread has none.
- **Scope** — bot messages, archived channels and deleted users are left out. Add them with `--include-bots`, `--include-archived` and `--include-deleted-users`.
- **Content** — messages by default. Widen it with `--content-types messages,files,channels,users`.
- **Order** — `--sort timestamp` finds keyword matches only, so the results can differ, not just their order.

`users` and `channels` also leave out bots and archived channels when you search by name. An exact ID finds them.

### Exit codes and errors

| Code | Meaning |
|---|---|
| `0` | Success |
| `1` | General error |
| `2` | Wrong usage (plain text, even with `--json`) |
| `3` | Authentication error |
| `4` | Rate limited |

When a `--json` command fails, the last line of stderr is `{"error": {"code", "message"}}`. If Slack refused the request, `code` is Slack's own error name, such as `channel_not_found`.

## Authentication

| | Browser login (PKCE) | Pasted token (static) |
|---|---|---|
| **Best for** | Using your own account | CI, bots, or a token you already have |
| **You need** | The app's client ID | An `xoxp-` or `xoxb-` token |
| **Bot token** | Not available | Can be registered alongside |
| **Expiry** | 12-hour tokens, renewed automatically. Log in again after 30 days without use | Never renewed automatically |

```bash
slack-cli auth login --client-id <client-id>   # browser
slack-cli auth login --method static           # asks for the tokens without showing them
```

Outside a terminal, pass tokens with `--user-token` and `--bot-token`, or use `--method pkce` and open the printed URL yourself.

### Prepare a Slack app

1. Create an app at [api.slack.com/apps](https://api.slack.com/apps).
2. Under **OAuth & Permissions**, add the scopes below to User Token Scopes.
3. On the same page, register `http://127.0.0.1:53682/callback` under Redirect URLs. `--port` changes the port.
4. On the same page, enable PKCE, then copy the client ID from **Basic Information**.

> [!WARNING]
> Once enabled, PKCE cannot be turned off without contacting Slack support.

<details>
<summary><b>User Token Scopes</b></summary>

<!-- scopes:user -->
```
bookmarks:read  bookmarks:write  channels:history  channels:read
chat:write  emoji:read  files:read  files:write
groups:history  groups:read  im:history  im:read
im:write  mpim:history  mpim:read  mpim:write
pins:read  pins:write  reactions:read  reactions:write
search:read.files  search:read.im  search:read.mpim  search:read.private
search:read.public  search:read.users  users:read  users:read.email
```
<!-- /scopes:user -->

</details>

<details>
<summary><b>Bot Token Scopes</b> (when you also use a bot token)</summary>

<!-- scopes:bot -->
```
bookmarks:read  bookmarks:write  channels:history  channels:read
chat:write  emoji:read  files:read  files:write
groups:history  groups:read  im:history  im:read
im:write  metadata.message:read  mpim:history  mpim:read
mpim:write  pins:read  pins:write  reactions:read
reactions:write  search:read.public  users:read  users:read.email
```
<!-- /scopes:bot -->

</details>

If a scope is not allowed, list it in `exclude_scopes` under [Configuration](#configuration). Only the commands that need it stop working.

### Which token is used

When several are set, the first one in this list is used.

1. The environment variables `SLACK_USER_TOKEN` and `SLACK_BOT_TOKEN`
2. The profile named by `--profile` or `SLACK_PROFILE`
3. The active profile (changed with `auth use`)

When a profile holds both tokens, commands that write use the bot token and search uses the user token. Tokens are stored only in `auth.json`, and each profile has its own cache and events.

## Configuration

`slack-cli config path` shows where the file is and `slack-cli config edit` opens it. Without a file, the defaults apply.

| Setting | Change it when |
|---|---|
| `[auth] client_id` | You do not want to pass `--client-id` at every login |
| `[auth] exclude_scopes` | The app or workspace does not allow a scope. A single refused scope fails the whole login |
| `[cache] channel_types` | DMs or group DMs should be in the name cache too |
| `[output] *_fields` | You want other fields by default |
| `[connection] app_distribution` | Your app is distributed to other workspaces outside the Marketplace: set `commercial_external`. Slack limits such an app to 15 messages a call and one call a minute |
| `[connection] timeout_seconds` | You upload or download large files |
| `[events]` | You use [Real-time Events](#real-time-events) |

<details>
<summary><b>Every setting and its default</b></summary>

```toml
[auth]
client_id = "1234.5678"          # no default
exclude_scopes = []

[cache]
ttl_users_hours = 168
ttl_channels_hours = 168
refresh_threshold_percent = 10   # reported as stale after 10% of the TTL
channel_types = ["public_channel", "private_channel"]   # + mpim, im
# data_path = "~/other/place"    # default: cache/ in the config directory

[output]                         # allowed values: the same as each command's --expand
users_fields    = ["id", "name", "real_name", "email"]
channels_fields = ["id", "name", "type", "members"]
messages_fields = ["ts", "user", "bot_id", "username", "text", "thread_ts", "reply_count", "subtype", "files", "metadata"]

[connection]
api_base_url = "https://slack.com/api"
rate_limit_per_minute = 20
app_distribution = "marketplace_or_internal"   # or commercial_external
timeout_seconds = 30

[retry]                          # for rate limits (429). Retry-After wins when Slack sends it
max_attempts = 3                 # including the first request
initial_delay_ms = 1000
max_delay_ms = 60000
exponential_base = 2.0

[events]
mode = "spool"                   # stream | spool | archive
store_body = false               # true also stores the text
store_raw = false                # true also carries Slack's own payload (for writing rules)
retention_days = 7
max_bytes = 268435456            # log size limit (256 MiB)
buffer = 1024                    # queue of events waiting to be handled
on_overflow = "drop_oldest"      # or drop_newest
backfill = true                  # recover missed messages on reconnect
backfill_max_channels = 20
backfill_max_age_hours = 24
# data_path = "~/other/place"    # default: events/ in the config directory

[[events.sink]]                  # without one: a single stdout sink
name = "agent"
type = "stdout"                  # stdout | exec | http
# command = ["my-agent"]         # exec: runs once per event, JSON on stdin
# url = "http://127.0.0.1:8080"  # http: POSTs the JSON
timeout_seconds = 30

[[events.rule]]                  # without one: only messages that mention you
name = "mention"
on = ["message"]
mentions_me = true

[[events.rule]]
name = "watched-thread"
on = ["message", "reaction_added", "reaction_removed"]
subscribe_emoji = "eyes"
```

</details>

### Environment variables

A `.env` in the working directory, or in the nearest parent that has one, is read too.

| Variable | Purpose |
|---|---|
| `SLACK_USER_TOKEN` | User token to use instead of a stored profile |
| `SLACK_BOT_TOKEN` | Bot token to use instead of a stored profile |
| `SLACK_APP_TOKEN` | App-level token for real-time events |
| `SLACK_PROFILE` | Profile to use (`--profile` wins) |
| `SLACK_CLI_CLIENT_ID` | Client ID for browser login (`--client-id` wins) |
| `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY` | Proxy. Real-time events support only an `http://` proxy |
| `SSL_CERT_FILE`, `SSL_CERT_DIR` | (Linux) CA certificates to trust instead of the system's |
| `RUST_LOG` | Log filter (e.g. `debug`). Wins over `--verbose` |
| `NO_COLOR` | Turns log color off |
| `EDITOR` | Editor that `config edit` opens |

## Real-time Events

A Socket Mode daemon receives Slack's events and keeps only those that match your rules.

```mermaid
flowchart TB
    slack["Slack"] -->|"Socket Mode"| daemon["slack-cli daemon<br/>keeps events that match a rule"]
    daemon --> log[("Event log")]
    daemon --> sink["Sink"]
    log -->|"pull: events pull"| agent["Agent"]
    sink -->|"push: exec · http"| agent
```

### Getting started

1. Turn on **Socket Mode** in your Slack app.
2. Under **Basic Information → App-Level Tokens**, create a token with the `connections:write` scope.
3. Under **Event Subscriptions → Subscribe to events on behalf of users**, add `message.channels`, `message.groups`, `message.im`, `message.mpim`, `reaction_added` and `reaction_removed`. These are not bot events, so no channel needs a bot invited.
4. Register the token and run.

```bash
slack-cli auth login --app-token xapp-...   # adds it to the current profile
slack-cli watch                             # see events right away
slack-cli daemon run                        # keep running, under launchd or systemd
```

`watch` and `daemon run` cannot run at the same time for one profile. The CLI does not store or renew `xoxe.xapp-` tokens, which change every 12 hours: renew them yourself, pass the new one in `SLACK_APP_TOKEN` and restart the daemon.

### Choosing how to receive

Use **only one**. With both, every event arrives twice.

| | pull (recommended) | push |
|---|---|---|
| **How** | Read with `events pull`, mark with `events ack` | An `exec` or `http` sink calls you at once |
| **If the agent was down** | Resumes, within the retention period | Those events are lost |
| **If handling fails** | Reads unacknowledged events again | Never retried |
| **Needs** | `mode` set to `spool` or `archive` | `[[events.sink]]` |

### Connecting an agent

```mermaid
sequenceDiagram
    participant A as Agent
    participant C as slack-cli
    A->>C: events pull --consumer agent --json
    C-->>A: events (seq 41, 42)
    A->>C: send (reply to 41)
    A->>C: events ack --through 41
    Note over A,C: Stop before the ack and 41 arrives again
```

The same event can arrive twice, so record the `id` of each handled event to avoid replying twice. Keep using one consumer name (`--consumer`): a new name reads every remaining event from the start.

<details>
<summary><b>Example: reply in the thread of every message a person wrote</b></summary>

```bash
set -euo pipefail
# Only plain messages, shared files, replies also sent to the channel, and /me.
written='.kind == "message" and ((.subtype // "") | IN("", "file_share", "thread_broadcast", "me_message"))'
batch=$(slack-cli events pull --consumer agent --limit 20 --json)
while IFS= read -r event; do
    [ -n "$event" ] || continue
    seq=$(jq -er '.seq' <<<"$event")
    if jq -e "$written" <<<"$event" >/dev/null; then
        ts=$(jq -er '.thread_ts // .ts' <<<"$event")
        ch=$(jq -er '.channel' <<<"$event")
        id=$(jq -er '.id' <<<"$event")
        reply=$(my-agent "$event")
        metadata=$(jq -cn --arg id "$id" \
            '{event_type:"assistant_reply",event_payload:{source_event:$id}}')
        slack-cli send "$ch" --thread "$ts" -t "$reply" -m "$metadata"
    fi
    slack-cli events ack --consumer agent --through "$seq"
done <<<"$batch"
```

</details>

> [!WARNING]
> Send automatic replies with a bot token. Sent with a user token, they look as if you wrote them yourself.

### Retention

| `mode` | How long events stay in the log |
|---|---|
| `spool` | Until every consumer acknowledges them (the default) |
| `archive` | For `retention_days` |
| `stream` | Not stored. `events pull` does not work |

Both `spool` and `archive` delete events past `retention_days` (7 days) and `max_bytes` (256 MiB). By default (`store_body = false`) the log holds only references such as channel, `ts` and author. Read the text with `slack-cli thread`, or set `store_body = true`.

### Rules

| Condition | Events it matches |
|---|---|
| `mentions_me` | Messages that mention you |
| `keywords` | Messages containing a word (case-insensitive) |
| `from_users` | Messages from the listed users |
| `subscribe_emoji` | Later replies in a thread you reacted to with this emoji. Removing it stops them |
| `channels` | Conversation IDs the conditions above apply to. Names do not work |

`channels` narrows the scope; any one of the other conditions is enough to match. Your own messages match only with `include_own_messages = true`. A rule with `subscribe_emoji` needs `message`, `reaction_added` and `reaction_removed` in `on`.

### Limits to know

| Situation | Result | What to do |
|---|---|---|
| Two daemons use the same Slack app | Slack **splits** the events, and each gets only a part | Create one app per daemon |
| The connection drops | Channel messages and subscribed thread replies are recovered for the last 24 hours in up to 20 channels. Reactions, edits and deletions are lost | Adjust the range with the `backfill_*` settings |
| A sink is slow | Events are dropped once the queue (`buffer`) is full | Check `daemon status`, and use pull |
| A sink cannot write to stdout | The daemon stops writing to stdout | Restart the daemon, and read the rest with `events pull` |
| The subscribe emoji is on a reply | That thread is not subscribed | Put it on the thread's first message |

## Install and Update

| Environment | How |
|---|---|
| macOS, Linux | Run the install script below. It needs curl and Perl |
| Windows | Download the [latest zip](https://github.com/junyeong-ai/slack-cli/releases/latest/download/slack-cli-x86_64-pc-windows-msvc.zip) and put `slack-cli.exe` on your PATH |
| From source | Run the `cargo install` below with Rust 1.101.0 or later |

```bash
# Install. Run it again to update both the CLI and the skill
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/install.sh | bash

# Choose a version or a location (default: ~/.local/bin)
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/install.sh |
    SLACK_CLI_VERSION=v0.23.1 INSTALL_DIR="$HOME/bin" bash

# Update the CLI only
slack-cli self update

# Build from source
cargo install --locked --git https://github.com/junyeong-ai/slack-cli
```

- **Verification** — the SHA-256 of every download is checked, and its signature too when `cosign` is installed.
- **Skill** — installed to `~/.claude/skills/slack-workspace`. The previous skill is kept in `skill-backups/` in the config directory.

### Uninstall

```bash
# Remove only the CLI
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/uninstall.sh | bash

# Remove the skill and the configuration too
curl -fsSL https://raw.githubusercontent.com/junyeong-ai/slack-cli/main/scripts/uninstall.sh |
    bash -s -- --yes
```

> [!CAUTION]
> `--yes` deletes every login, the cache, skill backups and events you have not read. Slack will not send unread events again.

## Troubleshooting

| Symptom | Fix |
|---|---|
| A new channel or user is not found | Run `slack-cli cache refresh` |
| The error says `missing_scope` | Add the scope to the app and run `slack-cli auth login` again |
| The login expired | Run `slack-cli auth login` again |
| The `--profile` you gave is ignored | Unset `SLACK_USER_TOKEN` and `SLACK_BOT_TOKEN`. Check `.env` too |
| The cause is unclear | Add `-v` and read the debug logs |

## Support

- [GitHub Issues](https://github.com/junyeong-ai/slack-cli/issues)
- [Changelog](CHANGELOG.md)
- [Developer Guide](CLAUDE.md)
