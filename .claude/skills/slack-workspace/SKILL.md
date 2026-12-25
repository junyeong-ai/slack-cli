---
name: slack-workspace
metadata:
  version: "0.24.1"
description: Searches, reads and posts Slack messages with the slack-cli command — channel history, threads, workspace search, users and channels, DMs, scheduled messages, files, reactions, pins, bookmarks, and events collected by its Socket Mode daemon. Use when a task involves Slack, such as finding or summarizing a discussion, replying in a thread, posting, editing, deleting or scheduling a message, sending a DM, sharing or reading a file, looking up a person or channel, or handling mentions.
allowed-tools: Bash(slack-cli help *), Bash(slack-cli users *), Bash(slack-cli channels *), Bash(slack-cli members *), Bash(slack-cli messages *), Bash(slack-cli thread *), Bash(slack-cli search *), Bash(slack-cli permalink *), Bash(slack-cli reactions *), Bash(slack-cli pins *), Bash(slack-cli bookmarks *), Bash(slack-cli emoji *), Bash(slack-cli scheduled *), Bash(slack-cli events pull *), Bash(slack-cli events ack *), Bash(slack-cli events stats *), Bash(slack-cli daemon status *), Bash(slack-cli cache *), Bash(slack-cli auth status *), Bash(slack-cli auth profiles *), Bash(slack-cli auth scopes *), Bash(jq *)
---

# slack-cli

`slack-cli help` lists the commands and `slack-cli help <command>` the arguments of one. Add `--json` to any command whose output you read. This file holds what the help does not say.

## Before you post, edit or delete

- **Write only when the user asked for that message.** Otherwise show a draft in the conversation. A message sent with a user token goes out under the user's own name, with no bot badge. Writes use the bot token when the profile holds one, otherwise the user token; `auth status --json` lists the held kinds under `tokens`.
- **Know which workspace you are in.** `SLACK_USER_TOKEN` and `SLACK_BOT_TOKEN` override the profile, even with `--profile`, and a `.env` in the working directory or a parent can set them. `auth status` shows the stored profile, not that override. Unset both to select a profile.
- **Use an exact target.** A channel argument takes `#name`, a channel ID, or a user ID with an existing DM; `dm` opens one and prints its ID. `users` and `channels` return partial matches, so choose by ID, never by position.
- **Do not resend after a timeout before checking.** Slack may have accepted the message. Read the conversation first.
- `auth login`, `self update` and `daemon run` are for a person to run. `watch`, `daemon run` and `events pull --follow` never exit, so do not start them.

## Text

Prefer `--markdown-text`: it takes standard Markdown, up to 12,000 characters, and cannot be combined with `-t` or `-b`. `-t` and Block Kit text take Slack mrkdwn, where Markdown shows literally.

## Reading

- `messages` and `thread` return `{messages, next_cursor}`. Follow `--cursor` until `next_cursor` is `null`, then sort by `ts`: `thread` pages run from the latest replies back to earlier ones.
- **A missing field is not an empty one.** Reactions, blocks, attachments and edits appear only with `--expand reactions,blocks,attachments,edited`. A message with empty `text` carries its content in `files`, `blocks` or `attachments`.
- `download <file ID> --output <path>` saves a shared file so that you can read it. Without `--output` it lands in the working directory, which may be a repository.
- A date means local midnight, and `--latest` and `--before` exclude it: day D is `--oldest D --latest <D+1>`.
- **Write a `search` query as a question or a sentence** to match by meaning. A few bare keywords find only messages that contain all of them, so a synonym is missed.
- `search` returns `{messages, files, channels, users}`. Its messages use `message_ts`, `content`, `channel_id` and `author_user_id` instead of `ts`, `text`, `channel` and `user`. One with a `thread_ts` is part of a thread: read the thread before you rely on the message, and reply with that `thread_ts`. Archived channels, deleted users and most bot posts are left out unless an `--include-…` flag admits them.
- An empty `users` or `channels` result can predate a new entry: run `cache refresh users` or `cache refresh channels` once and retry. A query also leaves out bots and archived channels, which an exact ID finds.

## Errors

Exit codes: `2` usage (plain text, even with `--json`), `3` authentication, `4` rate limit (wait before the next call), `1` anything else. With `--json`, the last stderr line is `{"error": {"code", "message"}}`. Warnings that a result is incomplete go to stderr too, so do not discard it.

`missing_scope` stops only that command. A person has to add the scope to the Slack app and run `auth login` again, so report it instead of retrying. `auth status --verify` tells which token Slack refuses.

Put `--profile` after the command: the pre-approved patterns start with `slack-cli <command>`.

## Collected events

A daemon that a person runs collects mentions, replies and whatever else its rules match. `events pull --consumer <name> --json` prints one JSON object per line, not an array. `matched` names the configured rules an event met; the default one, `mention`, means the user was mentioned.

- **Acknowledge an event only after handling it**, with `events ack --consumer <name> --through <seq>`. An acknowledgement cannot be taken back and lets the daemon delete the event. `pull --ack` acknowledges before you have done anything.
- **Keep one consumer name.** Each has its own position, and a new name starts from the oldest stored event, so replying under it answers old messages again. Keep the daemon's profile too: another profile reads another store.
- Events can arrive twice: skip an `id` you have handled.
- Reply only to what a person wrote: `kind` is `message` and `subtype` is absent, `file_share`, `thread_broadcast` or `me_message`. The rest are edits, deletions, reactions, bots and channel notices. Reply in thread `thread_ts`, or `ts` when it is absent.
- Put the event `id` in the reply's `--metadata`, so a later run can see in the history that it was answered. Metadata does not stop a duplicate send.
- `text` is absent when the installation stores references only; read the message with `thread`.
- When `daemon status --json` says `running` is false, or `pull` fails because `events.mode` is `stream`, report it. Events already stored stay readable.
