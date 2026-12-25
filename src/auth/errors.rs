use std::path::PathBuf;
use thiserror::Error;

use super::credential::TokenKind;
use super::policy::TokenPolicy;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("no authentication is configured. run: slack-cli auth login")]
    NotConfigured,

    #[error("profile '{0}' is not in the auth store")]
    UnknownProfile(String),

    #[error(
        "authorization for profile '{0}' changed during this invocation; run the command again"
    )]
    AuthorizationChanged(String),

    #[error(
        "profile '{profile}' already maps to team '{existing_team}'; re-run with --profile NAME to save team '{team}' under a distinct name"
    )]
    ProfileNameConflict {
        profile: String,
        existing_team: String,
        team: String,
    },

    #[error(
        "user and bot credentials belong to different workspaces ({primary_team} and {secondary_team}); log in with credentials from the same workspace"
    )]
    WorkspaceMismatch {
        primary_team: String,
        secondary_team: String,
    },

    #[error("no token available for policy {policy} in profile '{profile}'")]
    NoTokenForPolicy {
        profile: String,
        policy: TokenPolicy,
    },

    #[error(
        "the {kind} token in profile '{profile}' has expired and carries no refresh token. \
         run: slack-cli auth login"
    )]
    NotRenewable { profile: String, kind: TokenKind },

    #[error("profile '{profile}' holds no {kind} token")]
    NoSuchToken { profile: String, kind: TokenKind },

    #[error(
        "no app-level token is available. Create one under Basic Information \u{2192} \
         App-Level Tokens with the connections:write scope, then run: \
         slack-cli auth login --app-token xapp-... (or set SLACK_APP_TOKEN)"
    )]
    NoAppToken,

    #[error(
        "the OAuth client that issued the {kind} token in profile '{profile}' is not recorded, \
         so the token cannot be renewed"
    )]
    ClientUnknown { profile: String, kind: TokenKind },

    #[error("could not renew the {kind} token in profile '{profile}'")]
    RenewalFailed {
        profile: String,
        kind: TokenKind,
        #[source]
        source: OAuthError,
    },

    #[error("renewing the {kind} token in profile '{profile}' returned a token of another kind")]
    RenewalMismatch { profile: String, kind: TokenKind },

    #[error(
        "the {kind} token in profile '{profile}' has expired and could not be renewed. \
         run: slack-cli auth login"
    )]
    ExpiredAfterFailedRenewal {
        profile: String,
        kind: TokenKind,
        #[source]
        cause: Box<AuthError>,
    },

    #[error("failed to read auth store at {path}")]
    StoreRead {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to write auth store at {path}")]
    StoreWrite {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("auth store at {path} is corrupted")]
    StoreParse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error(
        "auth store at {path} has schema version {found}, and this slack-cli reads only \
         {expected}. Use the slack-cli version that wrote it, or move the file away and run \
         `slack-cli auth login`"
    )]
    UnsupportedSchema {
        path: PathBuf,
        found: u32,
        expected: u32,
    },

    #[error("OAuth flow failed")]
    OAuth(#[from] OAuthError),

    #[error("internal: {0}")]
    Internal(String),
}

#[derive(Debug, Error)]
pub enum OAuthError {
    #[error("port {port} is already in use. close the conflicting process or pick another port")]
    PortInUse { port: u16 },

    #[error("callback received with a mismatched state parameter (possible CSRF)")]
    StateMismatch,

    #[error("Slack returned an error on the authorization callback: {0}")]
    AuthorizationDenied(String),

    #[error("callback URL was malformed: {0}")]
    MalformedCallback(String),

    #[error("token exchange failed: Slack returned '{0}'")]
    ExchangeFailed(String),

    #[error("token exchange response was missing field: {0}")]
    MissingField(&'static str),

    #[error("HTTP error during OAuth")]
    Http(#[from] reqwest::Error),

    #[error("I/O error during OAuth")]
    Io(#[from] std::io::Error),
}
