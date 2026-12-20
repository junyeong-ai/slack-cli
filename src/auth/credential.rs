use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use super::secret::{self, Secret};

/// How long before a recorded expiry a credential is treated as due for
/// renewal. Matches the window used by Slack's own SDKs, and leaves ample
/// room for a request issued now to complete before the deadline.
const RENEWAL_WINDOW: SignedDuration = SignedDuration::from_mins(120);

/// One Slack access token together with everything needed to keep it alive.
///
/// `expires_at = None` means no expiry is recorded, so no renewal is attempted.
/// It does not guarantee that Slack will continue to accept the token.
/// A recorded expiry and refresh token allow renewal before use.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Credential {
    #[serde(with = "secret::required")]
    pub token: Secret,

    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "secret::option"
    )]
    pub refresh_token: Option<Secret>,

    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::rfc3339::option"
    )]
    pub expires_at: Option<Timestamp>,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scopes: Vec<String>,
}

/// What a credential can do for a request issued now. Only the recorded expiry
/// starts a renewal, never an API error: Slack's `expires_in` is authoritative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// Usable as it stands.
    Ready,
    /// Close enough to expiry to be exchanged, and holding the refresh token
    /// that exchanges it.
    NeedsRenewal,
    /// Past its expiry with no refresh token to trade in.
    Expired,
}

impl Credential {
    /// A credential with no recorded expiry or refresh mechanism.
    pub fn permanent(token: Secret, scopes: Vec<String>) -> Self {
        Self {
            token,
            refresh_token: None,
            expires_at: None,
            scopes,
        }
    }

    pub fn expires(&self) -> bool {
        self.expires_at.is_some()
    }

    /// Whether the recorded expiry permits use, independently of renewal timing.
    /// Revocation and unrecorded expiry are determined by Slack.
    pub fn is_live(&self, now: Timestamp) -> bool {
        self.expires_at.is_none_or(|expiry| now < expiry)
    }

    pub fn readiness(&self, now: Timestamp) -> Readiness {
        let Some(expiry) = self.expires_at else {
            return Readiness::Ready;
        };
        if self.refresh_token.is_some() && now + RENEWAL_WINDOW >= expiry {
            return Readiness::NeedsRenewal;
        }
        if now >= expiry {
            return Readiness::Expired;
        }
        Readiness::Ready
    }
}

/// The three token axes a Slack app hands out. `User` and `Bot` are
/// installation credentials issued by OAuth; `App` authorizes app-level APIs,
/// including the Socket Mode connection. This CLI keeps its resolution and
/// lifecycle separate from the user/bot installation grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    User,
    Bot,
    App,
}

impl TokenKind {
    pub const ALL: [Self; 3] = [Self::User, Self::Bot, Self::App];

    /// The kinds the CLI's installation authorization can grant. `App` is absent by
    /// construction: asking Slack for an app-level scope in an installation
    /// grant fails the whole request, so the OAuth surface derives from this
    /// list and never from `ALL`.
    pub const OAUTH: [Self; 2] = [Self::User, Self::Bot];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Bot => "bot",
            Self::App => "app",
        }
    }
}

impl std::fmt::Display for TokenKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<Credential>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<Credential>,
    /// The app-level token (`xapp-`) that opens a Socket Mode connection.
    /// Absent from every profile until one is registered, which is why it
    /// carries a serde default: profiles written before it existed read back
    /// unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<Credential>,
}

impl TokenSet {
    pub fn get(&self, kind: TokenKind) -> Option<&Credential> {
        match kind {
            TokenKind::User => self.user.as_ref(),
            TokenKind::Bot => self.bot.as_ref(),
            TokenKind::App => self.app.as_ref(),
        }
    }

    pub fn set(&mut self, kind: TokenKind, credential: Credential) {
        match kind {
            TokenKind::User => self.user = Some(credential),
            TokenKind::Bot => self.bot = Some(credential),
            TokenKind::App => self.app = Some(credential),
        }
    }

    pub fn holds(&self, kind: TokenKind) -> bool {
        self.get(kind).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (TokenKind, &Credential)> {
        TokenKind::ALL
            .into_iter()
            .filter_map(|kind| self.get(kind).map(|c| (kind, c)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expiring_in(minutes: i64) -> Credential {
        Credential {
            token: secret::new("xoxe.xoxp-test"),
            refresh_token: Some(secret::new("xoxe-refresh")),
            expires_at: Some(Timestamp::now() + SignedDuration::from_mins(minutes)),
            scopes: vec![],
        }
    }

    fn without_refresh_token(minutes: i64) -> Credential {
        Credential {
            refresh_token: None,
            ..expiring_in(minutes)
        }
    }

    #[test]
    fn permanent_credentials_are_always_ready() {
        let credential = Credential::permanent(secret::new("xoxp-static"), vec![]);
        assert!(!credential.expires());
        assert_eq!(credential.readiness(Timestamp::now()), Readiness::Ready);
    }

    #[test]
    fn renewal_is_due_inside_the_window_and_after_expiry() {
        assert_eq!(
            expiring_in(119).readiness(Timestamp::now()),
            Readiness::NeedsRenewal
        );
        assert_eq!(
            expiring_in(-1).readiness(Timestamp::now()),
            Readiness::NeedsRenewal
        );
    }

    #[test]
    fn renewal_is_not_due_outside_the_window() {
        assert_eq!(
            expiring_in(121).readiness(Timestamp::now()),
            Readiness::Ready
        );
        assert_eq!(
            expiring_in(720).readiness(Timestamp::now()),
            Readiness::Ready
        );
    }

    #[test]
    fn liveness_tracks_the_expiry_alone() {
        let now = Timestamp::now();
        assert!(Credential::permanent(secret::new("xoxp"), vec![]).is_live(now));
        assert!(expiring_in(1).is_live(now));
        assert!(!expiring_in(-1).is_live(now));
    }

    #[test]
    fn a_credential_that_cannot_be_renewed_is_used_until_it_actually_expires() {
        assert_eq!(
            without_refresh_token(30).readiness(Timestamp::now()),
            Readiness::Ready
        );
        assert_eq!(
            without_refresh_token(-1).readiness(Timestamp::now()),
            Readiness::Expired
        );
    }

    #[test]
    fn token_set_round_trips_by_kind() {
        let mut tokens = TokenSet::default();
        tokens.set(TokenKind::Bot, expiring_in(600));
        assert!(tokens.get(TokenKind::User).is_none());
        assert!(tokens.get(TokenKind::Bot).is_some());
        assert_eq!(tokens.iter().count(), 1);

        tokens.set(
            TokenKind::App,
            Credential::permanent(secret::new("xapp-1-A-1-abc"), vec![]),
        );
        assert!(tokens.holds(TokenKind::App));
        assert_eq!(tokens.iter().count(), 2);
    }

    /// A profile written before app-level tokens existed must read back
    /// unchanged, and one holding no app token must not grow the field.
    #[test]
    fn an_absent_app_token_neither_fails_to_read_nor_is_written() {
        let stored = serde_json::json!({ "user": { "token": "xoxp-old" } });
        let tokens: TokenSet = serde_json::from_value(stored).unwrap();
        assert!(tokens.holds(TokenKind::User));
        assert!(!tokens.holds(TokenKind::App));

        let written = serde_json::to_value(&tokens).unwrap();
        assert!(written.get("app").is_none());
    }

    #[test]
    fn the_oauth_kinds_exclude_the_app_axis() {
        assert!(!TokenKind::OAUTH.contains(&TokenKind::App));
        assert_eq!(TokenKind::OAUTH.len(), 2);
        assert_eq!(TokenKind::ALL.len(), 3);
    }
}
