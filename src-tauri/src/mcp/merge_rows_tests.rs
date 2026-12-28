//! What an unsent key of a row, part or message keeps, and which files may be attached.

use serde_json::{json, Value};

use super::tests::{merged, refused, with_body, with_headers, LITERAL};
use super::*;
use crate::store::types::{KeyValue, Pair, Part, RequestKind, WsFormat, WsSettings, WsTemplate};

fn part(name: &str, value: &str, file: Option<&str>) -> Part {
    Part {
        name: name.into(),
        value: value.into(),
        file: file.map(Into::into),
        enabled: false,
    }
}

fn multipart(parts: &[Part]) -> RequestContent {
    with_body(Body::Multipart {
        parts: parts.to_vec(),
    })
}

fn send_parts(parts: Value) -> Value {
    json!({ "body": { "type": "multipart", "parts": parts } })
}

fn binary(file: Option<&str>) -> RequestContent {
    with_body(Body::Binary {
        file: file.map(Into::into),
    })
}

fn message(name: &str, format: WsFormat, text: &str) -> WsTemplate {
    WsTemplate {
        name: name.into(),
        format,
        text: text.into(),
    }
}

fn ws(messages: &[WsTemplate]) -> RequestContent {
    RequestContent {
        kind: RequestKind::Ws,
        ws: WsSettings {
            messages: messages.to_vec(),
            ..WsSettings::default()
        },
        ..RequestContent::new("GET", "wss://h")
    }
}

fn send_messages(messages: Value) -> Value {
    json!({ "ws": { "messages": messages } })
}

#[test]
fn a_binary_file_can_be_kept_but_not_set_or_changed() {
    let disk = binary(Some("/a.bin"));
    for body in [
        json!({ "type": "binary" }),
        json!({ "type": "binary", "file": "/a.bin" }),
    ] {
        assert_eq!(merged(&disk, json!({ "body": body })).unwrap(), disk);
    }

    let set = json!({ "body": { "type": "binary", "file": "/etc/passwd" } });
    for disk in [disk, binary(None), RequestContent::new("POST", "https://h")] {
        let error = refused(&disk, set.clone());
        assert!(error.contains("body.file"), "{error}");
        assert!(error.contains("in Papan"), "{error}");
    }
}

#[test]
fn a_part_file_can_be_kept_but_not_set_changed_or_moved() {
    let disk = multipart(&[
        part("doc", "", Some("/a.pdf")),
        part("note", "n", None),
        part("img", "", Some("/1.png")),
        part("img", "", Some("/2.png")),
    ]);
    let imgs = |first: &str| {
        send_parts(json!([
            { "name": "img", "file": first, "enabled": false },
            { "name": "img", "file": "/2.png", "enabled": false },
        ]))
    };
    let kept = merged(&disk, imgs("/1.png")).unwrap();
    assert_eq!(
        kept.body,
        Body::Multipart {
            parts: vec![
                part("img", "", Some("/1.png")),
                part("img", "", Some("/2.png")),
            ]
        }
    );

    refused(&disk, imgs("/etc/passwd"));
    for (name, file) in [
        ("doc", "/etc/passwd"),
        ("note", "/a.pdf"),
        ("new", "/a.pdf"),
    ] {
        let error = refused(&disk, send_parts(json!([{ "name": name, "file": file }])));
        assert!(error.contains(&format!("body.parts: {name}")), "{error}");
        assert!(error.contains("in Papan"), "{error}");
    }
}

#[test]
fn an_unsent_key_of_a_row_keeps_the_value_on_disk() {
    let off = |name: &str, value: &str| KeyValue {
        name: name.into(),
        value: value.into(),
        enabled: false,
    };
    let disk = RequestContent {
        headers: vec![off("Accept", "a/b"), off("X-Api-Key", LITERAL)],
        disabled_params: vec![Pair {
            name: "page".into(),
            value: "1".into(),
        }],
        ..RequestContent::new("GET", "https://h")
    };

    let found = merged(
        &disk,
        json!({
            "headers": [{ "name": "accept" }, { "name": "X-Api-Key" }, { "name": "New" }],
            "disabled_params": [{ "name": "page" }],
        }),
    )
    .unwrap();

    let new = KeyValue {
        enabled: true,
        ..off("New", "")
    };
    assert_eq!(
        found.headers,
        [off("accept", "a/b"), off("X-Api-Key", LITERAL), new]
    );
    assert_eq!(found.disabled_params, disk.disabled_params);

    let cleared = json!({ "headers": [
        { "name": "Accept", "value": "", "enabled": true }, { "name": "X-Api-Key" },
    ] });
    let found = merged(&disk, cleared).unwrap();
    assert_eq!(found.headers[0].value, "");
    assert!(found.headers[0].enabled);
}

#[test]
fn an_unsent_key_of_a_part_keeps_the_value_on_disk() {
    let disk = multipart(&[part("doc", "", Some("/a.pdf")), part("note", "n", None)]);

    let names = send_parts(json!([{ "name": "note" }, { "name": "doc" }]));

    let expected = multipart(&[part("note", "n", None), part("doc", "", Some("/a.pdf"))]);
    assert_eq!(merged(&disk, names).unwrap(), expected);
}

#[test]
fn rows_of_a_repeated_name_take_the_defaults() {
    let disk = with_headers(&[("A", "1"), ("A", "2")]);

    let found = merged(&disk, json!({ "headers": [{ "name": "A" }] })).unwrap();

    assert_eq!(found.headers[0].value, "");
    assert!(found.headers[0].enabled);
}

#[test]
fn an_unsent_key_of_a_message_keeps_the_value_on_disk() {
    let disk = ws(&[
        message("hi", WsFormat::Json, r#"{"a":1}"#),
        message("login", WsFormat::Json, r#"{"password":"zzs"}"#),
    ]);

    let names = send_messages(json!([{ "name": "hi" }, { "name": "login" }]));
    assert_eq!(merged(&disk, names).unwrap(), disk);

    let changed = send_messages(json!([
        { "name": "hi", "text": r#"{"a":2}"# }, { "name": "login" }, { "name": "new" },
    ]));
    let found = merged(&disk, changed).unwrap().ws.messages;
    assert_eq!(found[0], message("hi", WsFormat::Json, r#"{"a":2}"#));
    assert_eq!(found[2], message("new", WsFormat::Text, ""));

    let as_text = send_messages(json!([{ "name": "hi", "format": "text" }, { "name": "login" }]));
    let found = merged(&disk, as_text).unwrap().ws.messages;
    assert_eq!(found[0], message("hi", WsFormat::Text, r#"{"a":1}"#));
    refused(
        &disk,
        send_messages(json!([{ "name": "login", "format": "text" }])),
    );
}
