# slack-cli

Rust CLI for the Slack Web API, with a Socket Mode event daemon and a SQLite cache.

`src/auth`, `src/cache`, `src/events` and `src/slack` each have a `CLAUDE.md` with the mistakes that cost most there. Read it before you change that module.

## Checks

```bash
cargo nextest run --profile ci --all-features --workspace --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

- Tests serve Slack from `127.0.0.1`. In a shell that sets `HTTP_PROXY` or `HTTPS_PROXY`, such as a sandbox, add `127.0.0.1,localhost` to `NO_PROXY`, or the mocked calls go to the proxy and fail.
- CI also runs `cargo deny --all-features --locked check`, `actionlint`, `zizmor .github`, and `bash -n` and `shellcheck` on `scripts/install.sh` and `scripts/uninstall.sh`. Run the ones that cover what you changed.
- `rust-toolchain.toml` and `rust-version` in `Cargo.toml` name the same release. A bump raises both, and the badge, build and requirements lines in both READMEs.

## Steps that reach users or cannot be undone

- **`cargo run` uses the real installation.** It opens the same `auth.json` and event stores as the installed CLI, so a writing command acts in a live workspace, and a raised auth or event `SCHEMA_VERSION` upgrades those files to a form the installed release refuses. On Unix, set `XDG_CONFIG_HOME` to a scratch directory.
- **Pushing a `v*` tag publishes.** Once the checks pass, `install.sh` and `self update` serve that release to every user. The workflow does not compare the tag with `Cargo.toml`, and `install.sh` refuses a binary whose version differs. `Cargo.lock`, the skill's `metadata.version` and `CHANGELOG.md` carry the version too.
- **An admin's push to `main` skips the ruleset**, so nothing checks the commit first. Run the checks above before pushing.
- **The `main` ruleset requires CI jobs by exact name** and is a repository setting (`gh api repos/junyeong-ai/slack-cli/rulesets`). Renaming a required job, changing the test matrix or filtering when one runs leaves every pull request waiting on a check that never reports, so update the ruleset when such a change merges. Compatible Dependabot updates merge unattended on those checks alone.

## Rules

- **A command acts on one exact target.** A channel is an ID or one exact cached name. Never pick a discovery result by position.
- **The README is the user reference.** Flags, scopes and field tables live there, not in a `CLAUDE.md`. `README.en.md` is a full translation: change both. Tests compare only their headings and identifier tables.
- **Output stays lean.** A new output field is opt-in through `--expand` unless every caller needs it. A changed default also updates both READMEs and the skill.
- **`slack/` does not know the output mode.** When `--json` changes what to ask Slack for, `main.rs` turns the flag into request options. Under `--json`, every stderr line is a JSON object too, prompts included.
- **A person reads local time.** Text output shows an instant through `local_time`; JSON and stored files write it through `rfc3339` or as epoch seconds.
- **SQLite stays off the async runtime.** From async code, go through the `execute` of `SqliteCache`, `EventState` or `EventRuntime`, and never hold a connection or transaction across an await.
- **`paths.rs` resolves every location.** No other module reads `HOME` or `XDG_CONFIG_HOME`.
- **`net.rs` opens every connection.** `clippy.toml` rejects the other constructors except `reqwest::Client::default()`, which it cannot name.
