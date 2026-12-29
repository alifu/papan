//! The merge rules on content in memory. Secrets are in `merge_secret_tests`, what reaches
//! the disk in `merge_store_tests`.

use serde_json::{json, Value};

use super::super::mask;
use super::super::mask::tests::{http_cases, other_cases, JWT};
use super::*;
use crate::store::types::{
    KeyValue, RequestKind, Scripts, Settings, WsFormat, WsSettings, WsTemplate,
};

pub(super) const LITERAL: &str = "zzs-literal";

pub(super) fn patch(value: Value) -> ContentPatch {
    serde_json::from_value(value).unwrap()
}

pub(super) fn merged(disk: &RequestContent, value: Value) -> Result<RequestContent, AppError> {
    merge(disk, &patch(value)).map(|merged| merged.content)
}

pub(super) fn refused(disk: &RequestContent, value: Value) -> String {
    let error = merged(disk, value.clone()).expect_err(&value.to_string());
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert!(!format!("{error:?}").contains("zzs"), "{error:?}");
    error.message
}

pub(super) fn rows(pairs: &[(&str, &str)]) -> Vec<KeyValue> {
    let row = |(name, value): &(&str, &str)| KeyValue {
        name: (*name).into(),
        value: (*value).into(),
        enabled: true,
    };
    pairs.iter().map(row).collect()
}

pub(super) fn with_headers(pairs: &[(&str, &str)]) -> RequestContent {
    RequestContent {
        headers: rows(pairs),
        ..RequestContent::new("GET", "https://h/a")
    }
}

pub(super) fn with_body(body: Body) -> RequestContent {
    RequestContent {
        body,
        ..RequestContent::new("POST", "https://h/a")
    }
}

pub(super) fn with_json(text: &str) -> RequestContent {
    with_body(Body::Json { text: text.into() })
}

pub(super) fn json_text(content: &RequestContent) -> &str {
    let Body::Json { text } = &content.body else {
        panic!("not a JSON body")
    };
    text
}

pub(super) fn with_bearer(token: &str) -> RequestContent {
    RequestContent {
        auth: Auth::Bearer {
            token: token.into(),
        },
        ..RequestContent::new("GET", "https://h/a")
    }
}

#[test]
fn unsent_fields_are_kept() {
    for (_, disk) in http_cases().into_iter().chain(other_cases()) {
        let expected = RequestContent {
            settings: Settings {
                timeout_ms: 5,
                ..disk.settings
            },
            ..disk.clone()
        };

        let found = merged(&disk, json!({ "settings": { "timeout_ms": 5 } })).unwrap();

        assert_eq!(found, expected);
    }
}

#[test]
fn unknown_arguments_are_rejected() {
    for value in [
        json!({ "uri": "x" }),
        json!({ "headers": [{ "name": "a", "val": "b" }] }),
        json!({ "body": { "type": "json", "txt": "" } }),
        json!({ "auth": { "type": "bearer", "password": "" } }),
        json!({ "auth": { "type": "none", "password": "" } }),
        json!({ "soap": { "wsdl": { "uri": "x" } } }),
    ] {
        assert!(
            serde_json::from_value::<ContentPatch>(value.clone()).is_err(),
            "{value}"
        );
    }
}

#[test]
fn the_kind_cannot_change() {
    let disk = RequestContent::new("GET", "https://h");

    refused(&disk, json!({ "kind": "ws" }));
    assert_eq!(merged(&disk, json!({ "kind": "http" })).unwrap(), disk);
}

#[test]
fn reordered_headers_and_params_keep_their_secrets() {
    let disk = RequestContent {
        url: "https://h/a?api_key=zzs-1&page=1&token=zzs-2".into(),
        ..with_headers(&[("X-Api-Key", LITERAL), ("Accept", "a/b"), ("X-Trace", JWT)])
    };

    let found = merged(
        &disk,
        json!({
            "url": "https://h/b?token=<hidden>&page=2&api_key=%3Chidden%3E",
            "headers": [
                { "name": "x-trace", "value": "<hidden>" },
                { "name": "New", "value": "1" },
                { "name": "x-api-key", "value": "<hidden>", "enabled": false },
            ],
        }),
    )
    .unwrap();

    assert_eq!(found.url, "https://h/b?token=zzs-2&page=2&api_key=zzs-1");
    let values: Vec<_> = found.headers.iter().map(|h| h.value.as_str()).collect();
    assert_eq!(values, [JWT, "1", LITERAL]);
    assert!(!found.headers[2].enabled);
}

#[test]
fn url_userinfo_is_kept_by_position_and_other_places_need_the_whole_url() {
    let disk = RequestContent::new("GET", "https://ann:zzs@h/a?page=1");
    let found = merged(&disk, json!({ "url": "https://<hidden>@h/b" })).unwrap();
    assert_eq!(found.url, "https://ann:zzs@h/b");
    refused(&disk, json!({ "url": "https://h/a" }));
    refused(&disk, json!({ "url": "https://h/<hidden>" }));

    let in_path = RequestContent::new("GET", format!("https://h/{JWT}/a"));
    let unchanged = json!({ "url": "https://h/<hidden>/a" });
    assert_eq!(merged(&in_path, unchanged).unwrap(), in_path);
    refused(&in_path, json!({ "url": "https://h/<hidden>/b" }));
}

#[test]
fn withheld_text_is_kept_only_whole() {
    let disk = with_body(Body::Xml {
        text: "<Password>zzs</Password>".into(),
    });
    let xml = |text: &str| json!({ "body": { "type": "xml", "text": text } });

    assert_eq!(merged(&disk, xml("<hidden>")).unwrap(), disk);
    assert_eq!(merged(&disk, xml("")).unwrap(), disk);
    assert_eq!(
        merged(&disk, json!({ "body": { "type": "xml" } })).unwrap(),
        disk
    );
    refused(&disk, xml("<a><hidden></a>"));
    refused(&disk, xml("<a/>"));
}

#[test]
fn an_edited_json_body_keeps_its_hidden_members() {
    let disk = with_json(
        r#"{"user":"ann","password":"zzs-\u0031","pin_key":12345678901234567890123,"n":1e2}"#,
    );
    let text = r#"{ "nested": {"password": "<hidden>"}, "id": 7,
        "pin_key": "<hidden>", "n": 100.0 }"#;

    let found = merged(&disk, json!({ "body": { "type": "json", "text": text } })).unwrap();

    assert_eq!(
        json_text(&found),
        r#"{ "nested": {"password": "zzs-\u0031"}, "id": 7,
        "pin_key": 12345678901234567890123, "n": 1e2 }"#
    );
}

#[test]
fn a_json_body_cannot_lose_move_or_break_a_hidden_member() {
    let disk = with_json(r#"{"user":"ann","password":"zzs"}"#);

    for text in [
        r#"{"user":"ann"}"#,
        r#"{"user":"ann","secret":"<hidden>"}"#,
        r#"{"user":"\u003chidden\u003e","password":"<hidden>"}"#,
        r#"{"<hidden>":{},"password":"<hidden>"}"#,
        r#"{"id":{{id}},"password":"<hidden>"}"#,
        "hello",
    ] {
        refused(&disk, json!({ "body": { "type": "json", "text": text } }));
    }
}

#[test]
fn a_changed_body_type_or_message_format_restores_nothing() {
    let disk = with_json(r#"{"password":"zzs"}"#);
    refused(&disk, json!({ "body": { "type": "text", "text": "a" } }));
    refused(&disk, json!({ "body": { "type": "none" } }));

    let ws = RequestContent {
        kind: RequestKind::Ws,
        ws: WsSettings {
            messages: vec![WsTemplate {
                name: "login".into(),
                format: WsFormat::Json,
                text: r#"{"password":"zzs"}"#.into(),
            }],
            ..WsSettings::default()
        },
        ..RequestContent::new("GET", "wss://h")
    };
    let message = |format: &str, text: &str| json!({ "ws": { "messages": [{ "name": "login", "format": format, "text": text }] } });
    refused(&ws, message("text", r#"{"password":"<hidden>"}"#));
    refused(&ws, message("text", "a"));
    refused(&ws, json!({ "ws": { "messages": [] } }));
    let edited = merged(&ws, message("json", r#"{"id":1,"password":"<hidden>"}"#)).unwrap();
    assert_eq!(edited.ws.messages[0].text, r#"{"id":1,"password":"zzs"}"#);
}

#[test]
fn duplicate_names_need_an_unchanged_sequence() {
    let disk = with_headers(&[
        ("Cookie", "zzs-1"),
        ("Accept", "a"),
        ("Cookie", "{{c}}"),
        ("cookie", "zzs-2"),
    ]);
    let cookies = |values: &[&str]| {
        let rows: Vec<Value> = values
            .iter()
            .map(|value| json!({ "name": "Cookie", "value": value }))
            .collect();
        json!({ "headers": rows })
    };

    let found = merged(&disk, cookies(&["<hidden>", "{{c}}", "<hidden>"])).unwrap();
    let values: Vec<_> = found.headers.iter().map(|h| h.value.as_str()).collect();
    assert_eq!(values, ["zzs-1", "{{c}}", "zzs-2"]);

    assert!(refused(&disk, cookies(&["<hidden>", "<hidden>"])).contains("more than one"));
    refused(&disk, cookies(&["{{c}}", "<hidden>", "<hidden>"]));
    refused(&disk, cookies(&["<hidden>"]));
}

#[test]
fn messages_of_one_name_and_binary_messages_are_kept_whole() {
    let message = |format, text: &str| WsTemplate {
        name: "m".into(),
        format,
        text: text.into(),
    };
    let ws = |messages: Vec<WsTemplate>| RequestContent {
        kind: RequestKind::Ws,
        ws: WsSettings {
            messages,
            ..WsSettings::default()
        },
        ..RequestContent::new("GET", "wss://h")
    };
    let sent = |messages: &[(&str, &str)]| {
        let messages: Vec<Value> = messages
            .iter()
            .map(|(format, text)| json!({ "name": "m", "format": format, "text": text }))
            .collect();
        json!({ "ws": { "messages": messages } })
    };

    let two = ws(vec![
        message(WsFormat::Text, "AUTH zzs-1"),
        message(WsFormat::Text, "AUTH zzs-2"),
    ]);
    let both = sent(&[("text", "<hidden>"), ("text", "")]);
    assert_eq!(merged(&two, both).unwrap(), two);
    refused(&two, sent(&[("text", "<hidden>")]));

    let binary = ws(vec![message(WsFormat::Binary, "enpz")]);
    assert_eq!(
        merged(&binary, sent(&[("binary", "<hidden>")])).unwrap(),
        binary
    );
    refused(&binary, sent(&[("binary", "AAAA")]));
    let added = merge(&ws(Vec::new()), &patch(sent(&[("binary", "AAAA")]))).unwrap();
    assert_eq!(added.content.ws.messages[0].text, "AAAA");
    assert_eq!(added.warnings.len(), 1);
}

#[test]
fn swapped_json_entries_do_not_swap_their_secrets() {
    let disk =
        with_json(r#"[{"user":"a","password":"zzs-1"},{"user":"b","password":"zzs-2"},{"n":1}]"#);
    let body = |text: &str| json!({ "body": { "type": "json", "text": text } });
    let (a, b) = (
        r#"{"user":"a","password":"<hidden>"}"#,
        r#"{"user":"b","password":"<hidden>"}"#,
    );

    refused(&disk, body(&format!("[{b},{a}]")));
    let found = merged(&disk, body(&format!("[{a},{b},2]"))).unwrap();
    assert_eq!(
        json_text(&found),
        r#"[{"user":"a","password":"zzs-1"},{"user":"b","password":"zzs-2"},2]"#
    );
}

#[test]
fn a_marker_with_nothing_to_keep_is_rejected_and_named() {
    let disk = with_headers(&[("X-Api-Key", LITERAL), ("X-Api-Ref", "{{k}}")]);
    let headers = |name: &str, value: &str| {
        json!({ "headers": [
            { "name": "X-Api-Key", "value": "<hidden>" },
            { "name": name, "value": value },
        ] })
    };

    let error = refused(&disk, headers("X-New-Key", "<hidden>"));
    assert!(error.contains("headers: x-new-key"), "{error}");
    refused(&disk, headers("X-Api-Ref", "<hidden>"));
    refused(&disk, headers("X-Other", "Bearer <hidden>"));
    refused(&disk, headers("<hidden>", "a"));
    refused(
        &disk,
        json!({ "headers": [{ "name": "Renamed-Key", "value": "<hidden>" }] }),
    );
    for other in [
        json!({ "method": "<hidden>" }),
        json!({ "url": "https://h/?q=<hidden>" }),
        json!({ "disabled_params": [{ "name": "token", "value": "<hidden>" }] }),
        json!({ "auth": { "type": "basic", "username": "<hidden>" } }),
        json!({ "auth": { "type": "oauth2", "scope": "<hidden>" } }),
        json!({ "scripts": { "pre_request": "<hidden>" } }),
        json!({ "soap": { "action": "<hidden>" } }),
        json!({ "grpc": { "message": "<hidden>", "protos": ["<hidden>"] } }),
        json!({ "ws": { "subprotocols": ["<hidden>"] } }),
        json!({ "subscription": { "init_payload": "{\"token\":\"<hidden>\"}" } }),
        json!({ "body": { "type": "binary", "file": "<hidden>" } }),
    ] {
        refused(&disk, other);
    }
}

#[test]
fn scripts_left_off_cannot_be_turned_on() {
    let disk = RequestContent {
        scripts: Scripts {
            enabled: false,
            ..Scripts::default()
        },
        ..RequestContent::new("GET", "https://h")
    };

    refused(&disk, json!({ "scripts": { "enabled": true } }));
    assert!(merged(&disk, json!({ "scripts": { "enabled": false } })).is_ok());
}

#[test]
fn a_stale_revision_is_a_conflict() {
    let disk = with_bearer(LITERAL);
    let current = mask::revision(&disk);
    let empty = patch(json!({}));

    assert!(update(&disk, &current, &empty).is_ok());
    let error = update(&disk, "0", &empty).err().unwrap();
    assert_eq!(error.code, ErrorCode::Conflict);

    // Hashing the secret would let its guesses be checked against the revision.
    assert_eq!(current, mask::revision(&with_bearer("zzs-other")));
    let moved = RequestContent::new("GET", "https://h/b");
    assert_ne!(current, mask::revision(&moved));
}
