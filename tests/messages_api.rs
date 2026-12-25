//! Integration tests for the Slack messages client against a mock Slack API.
//!
//! Covers the user-visible contract: chat.postMessage / chat.update / chat.delete
//! / chat.getPermalink request shapes and conversations.history's
//! `include_all_metadata=true` invariant, plus end-to-end metadata
//! round-tripping through `SlackMessage`.

use std::sync::Arc;

use secrecy::SecretString;
use serde_json::{Value, json};
use slack_cli::auth::{AuthLoadOptions, Authenticator, EnvOverrides};
use slack_cli::config::Config;
use slack_cli::slack::{MessageMetadata, MessagePayload, SlackClient, UploadOptions};
use wiremock::matchers::{
    body_partial_json, body_string_contains, header, method, path, query_param,
};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

fn secret(value: &str) -> SecretString {
    SecretString::new(value.to_string().into_boxed_str())
}

/// Slack expects POST bodies as JSON; capture the last request via a hook.
struct CaptureBody {
    sink: tokio::sync::mpsc::UnboundedSender<Value>,
    response: serde_json::Value,
}

impl Respond for CaptureBody {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        if let Ok(body) = serde_json::from_slice::<Value>(&req.body) {
            let _ = self.sink.send(body);
        } else {
            let _ = self
                .sink
                .send(json!({"_raw": String::from_utf8_lossy(&req.body)}));
        }
        ResponseTemplate::new(200).set_body_json(self.response.clone())
    }
}

fn capture(
    response: serde_json::Value,
) -> (CaptureBody, tokio::sync::mpsc::UnboundedReceiver<Value>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    (CaptureBody { sink: tx, response }, rx)
}

/// Returns the `SlackClient` plus the tempdir backing the (unused) auth store.
/// Bind the tempdir for the test's lifetime — dropping it cleans the fs.
async fn test_client(server: &MockServer) -> (SlackClient, tempfile::TempDir) {
    let mut config = Config::default();
    config.connection.api_base_url = server.uri();
    config.connection.rate_limit_per_minute = 600;
    // Slack's throttle is not under test here; the default distribution allows
    // one history or replies request a minute.
    config.connection.app_distribution =
        slack_cli::config::SlackAppDistribution::MarketplaceOrInternal;
    config.retry.initial_delay_ms = 1;
    config.retry.max_delay_ms = 10;

    let store_dir = tempfile::tempdir().unwrap();
    let store_path = store_dir.path().join("auth.json");

    let overrides = EnvOverrides {
        user_token: Some(secret("xoxp-test-user")),
        bot_token: Some(secret("xoxb-test-bot")),
        app_token: None,
    };
    let authenticator = Authenticator::load(AuthLoadOptions {
        store_path,
        api_base_url: server.uri(),
        overrides,
        explicit_profile: None,
    })
    .await
    .unwrap();

    let client = SlackClient::new(config, Arc::new(authenticator)).unwrap();
    (client, store_dir)
}

#[tokio::test]
async fn malformed_response_envelopes_cannot_acknowledge_writes_or_revocation() {
    let server = MockServer::start().await;
    let (client, _store) = test_client(&server).await;
    for response in [
        json!({"token": "xoxp-response-canary"}),
        json!(null),
        json!([]),
        json!({"ok": null}),
        json!({"ok": "true"}),
        json!({"ok": "false"}),
        json!({"ok": 1}),
    ] {
        server.reset().await;
        for endpoint in ["chat.delete", "auth.revoke"] {
            Mock::given(path(format!("/{endpoint}")))
                .respond_with(ResponseTemplate::new(200).set_body_json(response.clone()))
                .expect(1)
                .mount(&server)
                .await;
        }
        let deleted = client.messages.delete("C123", "1700000000.000100").await;
        let revoked = client.auth.revoke("xoxp-test-user").await;
        for (endpoint, error) in [
            ("chat.delete", deleted.err()),
            ("auth.revoke", revoked.err()),
        ] {
            let error = error.unwrap_or_else(|| panic!("{endpoint} accepted {response}"));
            let message = error.to_string();
            assert!(
                message.contains(endpoint) && message.contains("ok"),
                "{message}"
            );
            assert!(!message.contains("xoxp-response-canary"), "{message}");
        }
        server.verify().await;
    }
}

#[tokio::test]
async fn send_posts_blocks_metadata_and_thread() {
    let server = MockServer::start().await;
    let (responder, mut rx) = capture(json!({
        "ok": true,
        "channel": "C123",
        "ts": "1700000000.000200",
    }));
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(responder)
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;

    let payload = MessagePayload {
        text: Some("fallback".into()),
        blocks: Some(vec![
            json!({"type": "section", "text": {"type": "mrkdwn", "text": "*hello*"}}),
        ]),
        metadata: Some(MessageMetadata {
            event_type: "deploy_done".into(),
            event_payload: json!({"version": "1.2.3"}),
        }),
        ..Default::default()
    };

    let result = client
        .messages
        .send("C123", payload, Some("1700000000.000100"))
        .await
        .expect("send succeeds");

    assert_eq!(result.channel, "C123");
    assert_eq!(result.ts, "1700000000.000200");

    let body = rx.recv().await.unwrap();
    assert_eq!(body["channel"], json!("C123"));
    assert_eq!(body["text"], json!("fallback"));
    assert_eq!(body["blocks"][0]["type"], json!("section"));
    assert_eq!(body["thread_ts"], json!("1700000000.000100"));
    assert_eq!(body["metadata"]["event_type"], json!("deploy_done"));
    assert_eq!(body["metadata"]["event_payload"]["version"], json!("1.2.3"));
}

#[tokio::test]
async fn send_posts_markdown_text_verbatim() {
    let server = MockServer::start().await;
    let (responder, mut rx) = capture(json!({
        "ok": true,
        "channel": "C123",
        "ts": "1700000000.000200",
    }));
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(responder)
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let payload = MessagePayload {
        markdown_text: Some("**bold** and [link](https://example.com)".into()),
        ..Default::default()
    };
    client
        .messages
        .send("C123", payload, None)
        .await
        .expect("markdown send succeeds");

    let body = rx.recv().await.unwrap();
    assert_eq!(
        body["markdown_text"],
        json!("**bold** and [link](https://example.com)")
    );
    assert!(body.get("text").is_none());
    assert!(body.get("blocks").is_none());
}

/// Slack answers a split text with the last message's `ts`, so deleting or
/// editing by that alone would leave the rest in the channel.
#[tokio::test]
async fn send_lists_every_message_a_long_text_became() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "channel": "C123",
            "ts": "1700000000.000300",
            "split_message_timestamps": ["1700000000.000200", "1700000000.000300"],
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let payload = MessagePayload {
        text: Some("text".into()),
        ..Default::default()
    };
    let sent = client.messages.send("C123", payload, None).await.unwrap();

    assert_eq!(sent.ts, "1700000000.000300");
    assert_eq!(
        sent.split_message_timestamps,
        ["1700000000.000200", "1700000000.000300"]
    );
}

#[tokio::test]
async fn schedule_posts_the_time_content_and_thread() {
    let server = MockServer::start().await;
    let (responder, mut rx) = capture(json!({
        "ok": true,
        "channel": "C123",
        "scheduled_message_id": "Q1298393284",
        "post_at": 1792000000,
    }));
    Mock::given(method("POST"))
        .and(path("/chat.scheduleMessage"))
        .respond_with(responder)
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let payload = MessagePayload {
        markdown_text: Some("**standup** at 10".into()),
        ..Default::default()
    };
    let scheduled = client
        .messages
        .schedule("C123", 1792000000, payload, Some("1700000000.000100"))
        .await
        .unwrap();

    assert_eq!(scheduled.scheduled_message_id, "Q1298393284");
    assert_eq!(scheduled.post_at, 1792000000);
    let body = rx.recv().await.unwrap();
    assert_eq!(body["post_at"], json!(1792000000));
    assert_eq!(body["markdown_text"], json!("**standup** at 10"));
    assert_eq!(body["thread_ts"], json!("1700000000.000100"));
}

#[tokio::test]
async fn schedule_refuses_metadata_slack_would_never_post() {
    let server = MockServer::start().await;
    let (client, _store) = test_client(&server).await;
    let payload = MessagePayload {
        text: Some("later".into()),
        metadata: Some(MessageMetadata {
            event_type: "reminder".into(),
            event_payload: json!({}),
        }),
        ..Default::default()
    };

    let err = client
        .messages
        .schedule("C123", 1792000000, payload, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("--metadata"), "{err}");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn scheduled_collects_every_page() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.scheduledMessages.list"))
        .and(body_partial_json(json!({"cursor": "page-2"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "scheduled_messages": [
                {"id": "Q2", "channel_id": "C123", "post_at": 1792000600, "date_created": 1791000000, "text": "second"}
            ],
            "response_metadata": {"next_cursor": ""},
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat.scheduledMessages.list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "scheduled_messages": [
                {"id": "Q1", "channel_id": "C123", "post_at": 1792000000, "date_created": 1791000000, "text": "first"}
            ],
            "response_metadata": {"next_cursor": "page-2"},
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let scheduled = client.messages.scheduled(Some("C123")).await.unwrap();

    let ids: Vec<&str> = scheduled
        .iter()
        .map(|message| message.id.as_str())
        .collect();
    assert_eq!(ids, ["Q1", "Q2"]);
}

#[tokio::test]
async fn send_rejects_empty_payload_without_calling_api() {
    let server = MockServer::start().await;
    // No mock registered: any HTTP call would 404 and surface as an error
    // distinct from the validation error below.
    let (client, _store) = test_client(&server).await;

    let err = client
        .messages
        .send("C123", MessagePayload::default(), None)
        .await
        .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("--text") && msg.contains("--blocks") && msg.contains("--attachments"));
}

#[tokio::test]
async fn update_clears_blocks_via_explicit_empty_array() {
    // chat.update with `blocks: []` is Slack's documented "remove blocks"
    // intent; the library must forward it untouched.
    let server = MockServer::start().await;
    let (responder, mut rx) = capture(json!({
        "ok": true,
        "channel": "C123",
        "ts": "1700000000.000200",
    }));
    Mock::given(method("POST"))
        .and(path("/chat.update"))
        .respond_with(responder)
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let payload = MessagePayload {
        blocks: Some(vec![]),
        ..Default::default()
    };
    client
        .messages
        .update("C123", "1700000000.000200", payload)
        .await
        .expect("clear-blocks update succeeds");

    let body = rx.recv().await.unwrap();
    assert_eq!(body["blocks"], json!([]));
    assert!(body.get("text").is_none());
    assert!(body.get("attachments").is_none());
}

#[tokio::test]
async fn update_omits_thread_ts_field() {
    let server = MockServer::start().await;
    let (responder, mut rx) = capture(json!({
        "ok": true,
        "channel": "C123",
        "ts": "1700000000.000200",
    }));
    Mock::given(method("POST"))
        .and(path("/chat.update"))
        .respond_with(responder)
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;

    let payload = MessagePayload {
        text: Some("edited".into()),
        ..Default::default()
    };
    client
        .messages
        .update("C123", "1700000000.000200", payload)
        .await
        .unwrap();

    let body = rx.recv().await.unwrap();
    assert_eq!(body["channel"], json!("C123"));
    assert_eq!(body["ts"], json!("1700000000.000200"));
    assert_eq!(body["text"], json!("edited"));
    assert!(body.get("thread_ts").is_none());
}

#[tokio::test]
async fn permalink_returns_url_from_chat_get_permalink() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/chat.getPermalink"))
        .and(query_param("channel", "C123"))
        .and(query_param("message_ts", "1700000000.000200"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "channel": "C123",
            "permalink": "https://acme.slack.com/archives/C123/p1700000000000200",
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let link = client
        .messages
        .permalink("C123", "1700000000.000200")
        .await
        .unwrap();
    assert_eq!(
        link,
        "https://acme.slack.com/archives/C123/p1700000000000200"
    );
}

#[tokio::test]
async fn history_always_requests_include_all_metadata() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/conversations.history"))
        .and(query_param("include_all_metadata", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [
                {
                    "ts": "1700000000.000300",
                    "user": "U123",
                    "text": "post-deploy ping",
                    "metadata": {
                        "event_type": "deploy_done",
                        "event_payload": {"version": "1.2.3"}
                    }
                }
            ],
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let (messages, _) = client
        .messages
        .history("C123", 10, None, None, None)
        .await
        .unwrap();

    assert_eq!(messages.len(), 1);
    let metadata = messages[0].metadata.as_ref().expect("metadata present");
    assert_eq!(metadata.event_type, "deploy_done");
    assert_eq!(metadata.event_payload["version"], json!("1.2.3"));
}

#[tokio::test]
async fn history_surfaces_next_cursor() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/conversations.history"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [
                {"ts": "1700000000.000300", "user": "U123", "text": "newest"}
            ],
            "response_metadata": {"next_cursor": "dXNlcjpVMDYxTkZUVDI="},
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let (messages, next_cursor) = client
        .messages
        .history("C123", 1, None, None, None)
        .await
        .unwrap();

    assert_eq!(messages.len(), 1);
    assert_eq!(next_cursor.as_deref(), Some("dXNlcjpVMDYxTkZUVDI="));
}

#[tokio::test]
async fn a_truncated_thread_reports_the_cursor_to_its_next_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/conversations.replies"))
        .and(query_param("cursor", "page-2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [
                {"ts": "1700000000.000100", "user": "U123", "text": "parent"},
                {"ts": "1700000000.000050", "user": "U789", "text": "older"}
            ],
            "response_metadata": {"next_cursor": ""},
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/conversations.replies"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [
                {"ts": "1700000000.000100", "user": "U123", "text": "parent"},
                {"ts": "1700000000.000200", "user": "U456", "text": "reply"}
            ],
            "response_metadata": {"next_cursor": "page-2"},
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let (first, cursor) = client
        .messages
        .replies("C123", "1700000000.000100", 2, None)
        .await
        .unwrap();
    assert_eq!(first.len(), 2);
    assert_eq!(cursor.as_deref(), Some("page-2"));

    let (rest, cursor) = client
        .messages
        .replies("C123", "1700000000.000100", 2, cursor.as_deref())
        .await
        .unwrap();
    assert_eq!(rest.len(), 1, "the repeated parent is dropped");
    assert_eq!(rest[0].text, "older");
    assert_eq!(cursor, None);
}

/// Slack answers a reply's `ts` with that reply alone and no cursor, which
/// reads as a thread of one message.
#[tokio::test]
async fn a_reply_ts_reads_every_page_of_the_thread_it_belongs_to() {
    const ROOT: &str = "1700000000.000100";
    const REPLY: &str = "1700000000.000200";
    let parent = json!({"ts": ROOT, "thread_ts": ROOT, "user": "U123", "text": "parent"});
    let reply = json!({"ts": REPLY, "thread_ts": ROOT, "user": "U456", "text": "reply"});
    let older =
        json!({"ts": "1700000000.000150", "thread_ts": ROOT, "user": "U789", "text": "older"});

    let server = MockServer::start().await;
    Mock::given(path("/conversations.replies"))
        .and(query_param("ts", REPLY))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [reply],
        })))
        .mount(&server)
        .await;
    Mock::given(path("/conversations.replies"))
        .and(query_param("ts", ROOT))
        .and(query_param("cursor", "page-2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [parent, older],
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(path("/conversations.replies"))
        .and(query_param("ts", ROOT))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [parent, reply],
            "response_metadata": {"next_cursor": "page-2"},
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let texts = |messages: Vec<slack_cli::slack::SlackMessage>| {
        messages.into_iter().map(|m| m.text).collect::<Vec<_>>()
    };

    let (first, cursor) = client
        .messages
        .replies("C123", REPLY, 2, None)
        .await
        .unwrap();
    assert_eq!(texts(first), ["parent", "reply"]);

    let (rest, cursor) = client
        .messages
        .replies("C123", REPLY, 2, cursor.as_deref())
        .await
        .unwrap();
    assert_eq!(texts(rest), ["older"]);
    assert_eq!(cursor, None);
}

#[tokio::test]
async fn api_error_surfaces_slack_error_code_as_typed_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": false,
            "error": "channel_not_found",
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let payload = MessagePayload {
        text: Some("hi".into()),
        ..Default::default()
    };
    let err = client
        .messages
        .send("C404", payload, None)
        .await
        .unwrap_err();

    match err.downcast_ref::<slack_cli::slack::SlackApiError>() {
        Some(slack_cli::slack::SlackApiError::Api { code, .. }) => {
            assert_eq!(code, "channel_not_found");
        }
        other => panic!("expected SlackApiError::Api, got {other:?}"),
    }
}

#[tokio::test]
async fn replies_always_requests_include_all_metadata() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/conversations.replies"))
        .and(query_param("include_all_metadata", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "messages": [
                {"ts": "1700000000.000100", "user": "U123", "text": "parent"},
                {"ts": "1700000000.000200", "user": "U456", "text": "reply"}
            ],
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let (messages, next_cursor) = client
        .messages
        .replies("C123", "1700000000.000100", 50, None)
        .await
        .unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(next_cursor, None);
}

#[tokio::test]
async fn dm_opens_one_conversation_for_the_listed_users() {
    let server = MockServer::start().await;
    let (responder, mut rx) = capture(json!({
        "ok": true,
        "channel": {"id": "G01MPIM00"},
    }));
    Mock::given(method("POST"))
        .and(path("/conversations.open"))
        .respond_with(responder)
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let channel = client
        .channels
        .open(&["U0000ALICE".into(), "U00000BOB".into()])
        .await
        .unwrap();

    assert_eq!(channel, "G01MPIM00");
    assert_eq!(
        rx.recv().await.unwrap()["users"],
        json!("U0000ALICE,U00000BOB")
    );
}

#[tokio::test]
async fn dm_refuses_targets_slack_cannot_open_before_any_request() {
    let server = MockServer::start().await;
    let (client, _store) = test_client(&server).await;

    let crowd: Vec<String> = (1..=9).map(|n| format!("U0000000{n}")).collect();
    let err = client.channels.open(&crowd).await.unwrap_err();
    assert!(err.to_string().contains("1 to 8"), "{err}");

    let err = client
        .channels
        .open(&["#general".into()])
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not a user ID"), "{err}");

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn upload_sends_bytes_without_the_token_and_shares_into_the_thread() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/files.getUploadURLExternal"))
        .and(body_string_contains("filename=report.md"))
        .and(body_string_contains("length=5"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "upload_url": format!("{}/upload/F01", server.uri()),
            "file_id": "F01",
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/F01"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/files.completeUploadExternal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "files": [{"id": "F01", "title": "Weekly"}],
        })))
        .mount(&server)
        .await;

    let (client, store) = test_client(&server).await;
    let report = store.path().join("report.md");
    std::fs::write(&report, "hello").unwrap();
    let file = client
        .files
        .upload(
            "C123",
            &report,
            UploadOptions {
                title: Some("Weekly".into()),
                initial_comment: Some("see attached".into()),
                thread_ts: Some("1700000000.000100".into()),
                alt_txt: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(file.id, "F01");
    let requests = server.received_requests().await.unwrap();
    let completion: std::collections::HashMap<String, String> = serde_urlencoded::from_bytes(
        &requests
            .iter()
            .find(|request| request.url.path() == "/files.completeUploadExternal")
            .unwrap()
            .body,
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&completion["files"]).unwrap(),
        json!([{"id": "F01", "title": "Weekly"}])
    );
    assert_eq!(completion["channel_id"], "C123");
    assert_eq!(completion["thread_ts"], "1700000000.000100");
    assert_eq!(completion["initial_comment"], "see attached");

    let upload = requests
        .iter()
        .find(|request| request.url.path() == "/upload/F01")
        .unwrap();
    assert_eq!(upload.body, b"hello");
    assert_eq!(upload.headers.get("content-length").unwrap(), "5");
    assert!(upload.headers.get("authorization").is_none());
}

#[tokio::test]
async fn upload_checks_the_file_and_target_before_reserving() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/conversations.list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "channels": [],
            "response_metadata": {"next_cursor": ""},
        })))
        .mount(&server)
        .await;
    Mock::given(path("/files.getUploadURLExternal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
        .expect(0)
        .mount(&server)
        .await;

    let (client, store) = test_client(&server).await;
    let err = client
        .files
        .upload("C123", store.path(), UploadOptions::default())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not a regular file"), "{err}");

    let report = store.path().join("report.md");
    std::fs::write(&report, "hello").unwrap();
    let err = client
        .files
        .upload("U0000ALICE", &report, UploadOptions::default())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("No existing DM"), "{err}");
}

#[tokio::test]
async fn a_failed_byte_upload_is_never_completed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/files.getUploadURLExternal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "upload_url": format!("{}/upload/F02", server.uri()),
            "file_id": "F02",
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/F02"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/files.completeUploadExternal"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true, "files": []})))
        .expect(0)
        .mount(&server)
        .await;

    let (client, store) = test_client(&server).await;
    let report = store.path().join("report.md");
    std::fs::write(&report, "hello").unwrap();
    let err = client
        .files
        .upload("C123", &report, UploadOptions::default())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("500"), "{err}");
}

#[tokio::test]
async fn delete_body_contains_channel_and_ts() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.delete"))
        .and(body_partial_json(
            json!({"channel": "C123", "ts": "1700000000.000200"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "channel": "C123",
            "ts": "1700000000.000200",
        })))
        .mount(&server)
        .await;

    let (client, _store) = test_client(&server).await;
    let result = client
        .messages
        .delete("C123", "1700000000.000200")
        .await
        .unwrap();
    assert_eq!(result.ts, "1700000000.000200");
}

#[tokio::test]
async fn rate_limited_writes_retry_only_after_an_explicit_rejection() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
        .up_to_n_times(1)
        .expect(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"ok":true,"channel":"C1","ts":"1.0"})),
        )
        .expect(1)
        .with_priority(2)
        .mount(&server)
        .await;
    let (client, _dir) = test_client(&server).await;
    let result = client
        .messages
        .send(
            "C1",
            MessagePayload {
                text: Some("hello".into()),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(result.ts, "1.0");
}

#[tokio::test]
async fn a_server_failure_does_not_replay_a_write_with_an_unknown_outcome() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(ResponseTemplate::new(500))
        .expect(1)
        .mount(&server)
        .await;
    let (client, _dir) = test_client(&server).await;
    let error = client
        .messages
        .send(
            "C1",
            MessagePayload {
                text: Some("hello".into()),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<slack_cli::slack::SlackApiError>(),
        Some(slack_cli::slack::SlackApiError::Http { .. })
    ));
}

#[tokio::test]
async fn malformed_retry_after_uses_bounded_backoff_and_stops_at_the_attempt_limit() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "invalid"))
        .expect(3)
        .mount(&server)
        .await;
    let (client, _dir) = test_client(&server).await;
    let error = client
        .messages
        .send(
            "C1",
            MessagePayload {
                text: Some("hello".into()),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref::<slack_cli::slack::SlackApiError>(),
        Some(slack_cli::slack::SlackApiError::RateLimitExhausted { attempts: 3, .. })
    ));
}

#[tokio::test]
async fn installation_identities_keep_the_human_principal_and_validate_the_bot() {
    use wiremock::matchers::header;
    let server = MockServer::start().await;
    for (token, identity) in [
        (
            "xoxp-test-user",
            json!({"ok":true,"team":"Team","team_id":"T1","user":"Human","user_id":"UHUMAN123"}),
        ),
        (
            "xoxb-test-bot",
            json!({"ok":true,"team":"Team","team_id":"T1","user":"Bot","user_id":"UBOT12345","bot_id":"BBOT12345"}),
        ),
    ] {
        Mock::given(path("/auth.test"))
            .and(header("authorization", format!("Bearer {token}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(identity))
            .expect(1)
            .mount(&server)
            .await;
    }
    let (client, _store) = test_client(&server).await;
    let identities = client.auth.identities().await.unwrap();
    assert_eq!(identities.primary.user_id, "UHUMAN123");
    assert_eq!(
        identities.secondary.unwrap().bot_id.as_deref(),
        Some("BBOT12345")
    );
}

#[tokio::test]
async fn installation_identities_reject_credentials_from_different_workspaces() {
    use wiremock::matchers::header;
    let server = MockServer::start().await;
    for (token, team) in [("xoxp-test-user", "T1"), ("xoxb-test-bot", "T2")] {
        Mock::given(path("/auth.test")).and(header("authorization", format!("Bearer {token}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok":true,"team":"Team","team_id":team,"user":"Actor","user_id":"UACTOR123"})))
            .mount(&server).await;
    }
    let (client, _store) = test_client(&server).await;
    assert!(matches!(
        client
            .auth
            .identities()
            .await
            .unwrap_err()
            .downcast_ref::<slack_cli::auth::AuthError>(),
        Some(slack_cli::auth::AuthError::WorkspaceMismatch { .. })
    ));
}

async fn serve_file(server: &MockServer, url: String) {
    Mock::given(path("/files.info"))
        .and(query_param("file", "F1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "ok": true,
            "file": {
                "id": "F1",
                "name": "report.pdf",
                "mimetype": "application/pdf",
                "url_private": url,
            },
        })))
        .mount(server)
        .await;
}

#[tokio::test]
async fn download_saves_the_contents_and_never_replaces_a_file() {
    let server = MockServer::start().await;
    serve_file(&server, format!("{}/files-pri/report.pdf", server.uri())).await;
    Mock::given(path("/files-pri/report.pdf"))
        .and(header("authorization", "Bearer xoxp-test-user"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"contents"))
        .expect(1)
        .mount(&server)
        .await;
    let (client, _store) = test_client(&server).await;
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("saved.pdf");

    let saved = client.files.download("F1", Some(&output)).await.unwrap();
    assert_eq!(saved.path, output);
    assert_eq!(saved.size, 8);
    assert_eq!(std::fs::read(&output).unwrap(), b"contents");

    std::fs::write(&output, "edited").unwrap();
    let err = client
        .files
        .download("F1", Some(&output))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("already exists"), "{err:#}");
    assert_eq!(std::fs::read(&output).unwrap(), b"edited");
}

/// An app picks the URL of a file it registers from elsewhere, so following
/// that URL, or a redirect to one, would hand the token to any host.
#[tokio::test]
async fn download_sends_the_token_to_no_host_but_slack() {
    let elsewhere = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"not slack"))
        .expect(0)
        .mount(&elsewhere)
        .await;

    for redirected in [false, true] {
        let server = MockServer::start().await;
        let url = if redirected {
            Mock::given(path("/files-pri/report.pdf"))
                .respond_with(ResponseTemplate::new(302).insert_header("location", elsewhere.uri()))
                .mount(&server)
                .await;
            format!("{}/files-pri/report.pdf", server.uri())
        } else {
            format!("{}/report.pdf", elsewhere.uri())
        };
        serve_file(&server, url).await;
        let (client, _store) = test_client(&server).await;
        let dir = tempfile::tempdir().unwrap();

        client
            .files
            .download("F1", Some(&dir.path().join("saved.pdf")))
            .await
            .unwrap_err();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
