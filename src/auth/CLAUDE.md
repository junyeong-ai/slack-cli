# auth/

A mistake here logs users out or puts one workspace's tokens under another's name.

- **Renew only through `Authenticator`.** Slack revokes a refresh token once it is used, so a renewal outside the store lock can spend the token a sibling process is using, and the user has to log in again.
- **Renewal follows the recorded expiry, never an API error.** Slack's `expires_in` is authoritative.
- **Raising `state::SCHEMA_VERSION` needs the old version's arm in `store::read` and a `migrate::from_vN`** with its own definition of the old shape. Without them every existing login is refused.
- **A login saves through `Authenticator::save_profile`**, which allows a workspace change only for a profile the user named. An automatic name that already belongs to another workspace is refused. A method that does not validate its token calls `slack.auth.test` first.
- **Never put an exposed token in a log, an error or `config.toml`.** `SecretString` masks its own `Debug` output, not the string `expose_secret` returns.
- **The callback port has no fallback.** Slack matches the redirect URI exactly, so a port the user did not register fails the login.
