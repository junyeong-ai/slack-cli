# slack-cli

Before pushing, run what `.github/workflows/ci.yml`, `lint.yml` and `supply-chain.yml` run. Tests serve Slack from `127.0.0.1`: in a shell that sets `HTTP_PROXY` or `HTTPS_PROXY`, add `127.0.0.1,localhost` to `NO_PROXY`, or the mocked calls go to the proxy and fail.

A Rust bump changes `rust-toolchain.toml`, `rust-version` in `Cargo.toml`, and the badge, build and requirements lines in both READMEs.

## Steps that reach users or cannot be undone

- **`cargo run` uses the real installation.** It opens the same `auth.json` and event stores as the installed CLI, so a writing command acts in a live workspace, and a raised auth or event `SCHEMA_VERSION` upgrades those files to a form the installed release refuses. On Unix, set `XDG_CONFIG_HOME` to a scratch directory.
- **Never connect a development build with a running daemon's app token.** Slack splits an app's events across its connections, and the daemon lock covers one profile directory, so the real daemon loses what the other one receives.
- **Pushing a `v*` tag publishes** to every user of `install.sh` and `self update` once the checks pass. Nothing compares the tag with the version in `Cargo.toml`.
- **An admin's push to `main` skips the ruleset**, so nothing checks the commit first.
- **The `main` ruleset requires CI jobs by exact name** and is a repository setting (`gh api repos/junyeong-ai/slack-cli/rulesets`). Renaming a required job, changing the test matrix or filtering when one runs leaves every pull request waiting on a check that never reports, so update the ruleset when such a change merges. Compatible Dependabot updates merge unattended on those checks alone.

## Rules

- **A command acts on one exact target.** A channel is an ID or one exact cached name. Never pick a discovery result by position.
- **`README.en.md` is a full translation of `README.md`:** change both. Tests compare only their headings and identifier tables.
- **Output stays lean.** A new output field is opt-in through `--expand` unless every caller needs it. A changed default also updates both READMEs and the skill.
- **Under `--json`, every stderr line is a JSON object**, prompts included.
- **SQLite stays off the async runtime.** From async code, go through the `execute` of `SqliteCache`, `EventState` or `EventRuntime`, and never hold a connection or transaction across an await.
- **Build an HTTP client with `net::http_client_builder`.** `clippy.toml` rejects the other constructors except `reqwest::Client::default()`, which it cannot name.
