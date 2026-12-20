# slack/

- **Never replay a request whose outcome is unknown.** After a transport error or a 5xx, Slack may already have posted the message. Only a 429 is retried.
- **Never fall back to another sender.** A command resolves its target and acts with one credential: `api_call_in_conversation`, or `conversation` followed by `api_call_as`. A user ID resolves to an existing DM; only `dm` opens one.
- **Declare a scope only for a token kind Slack grants it to.** `API_METHODS` in `api_config.rs` decides what `auth login` requests, and Slack refuses the whole request over one invalid scope, so a wrong entry breaks every browser login. No test knows which scopes Slack accepts: check its documentation. Include the scope behind any optional argument the CLI always sends.
- **Never check scopes before a call.** A pasted token records none and a grant can differ from the configuration, so only Slack's `missing_scope` is reliable.
- **Name a client method after the Slack API verb**, without the noun: `messages.send`, `users.list`. Drop `get`: `messages.permalink`.

A new scope reaches existing users only after they register it on their Slack app and run `auth login` again.
