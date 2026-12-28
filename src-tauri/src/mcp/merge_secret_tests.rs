//! Which secrets a change may keep, drop or add, and where they may go.

use serde_json::json;

use super::super::mask::tests::{http_cases, JWT};
use super::tests::{
    merged, patch, refused, rows, with_bearer, with_body, with_headers, with_json, LITERAL,
};
use super::*;
use crate::store::types::{RequestKind, WsFormat, WsSettings, WsTemplate};

#[test]
fn a_hidden_row_auth_or_body_cannot_be_dropped() {
    let headers = with_headers(&[("Accept", "a"), ("X-Api-Key", LITERAL)]);
    let error = refused(
        &headers,
        json!({ "headers": [{ "name": "Accept", "value": "a" }] }),
    );
    assert!(error.contains("change it in Papan"), "{error}");
    refused(
        &RequestContent::new("GET", "https://h/?key=zzs"),
        json!({ "url": "https://h/" }),
    );
    refused(&with_bearer(LITERAL), json!({ "auth": { "type": "none" } }));

    let plain = with_headers(&[("Accept", "a")]);
    assert!(merged(&plain, json!({ "headers": [] }))
        .unwrap()
        .headers
        .is_empty());
}

#[test]
fn an_unsupported_section_can_be_left_alone_but_not_replaced() {
    let disk = RequestContent {
        auth: Auth::Unsupported,
        ..with_body(Body::Unsupported)
    };

    let same = json!({ "auth": { "type": "unsupported" }, "body": { "type": "unsupported" } });
    assert_eq!(merged(&disk, same.clone()).unwrap(), disk);
    refused(&disk, json!({ "auth": { "type": "none" } }));
    refused(&disk, json!({ "body": { "type": "none" } }));
    refused(&disk, json!({ "url": "https://other/a" }));
    refused(&RequestContent::new("GET", "https://h/a"), same);
}

#[test]
fn an_empty_string_keeps_a_hidden_value() {
    let disk = RequestContent {
        headers: rows(&[("X-Api-Key", LITERAL), ("Accept", "a")]),
        body: Body::Json {
            text: r#"{"password":"zzs"}"#.into(),
        },
        ..with_bearer(LITERAL)
    };

    let found = merged(
        &disk,
        json!({
            "auth": { "type": "bearer", "token": "" },
            "headers": [{ "name": "X-Api-Key" }, { "name": "Accept", "value": "" }],
            "body": { "type": "json", "text": r#"{"password":""}"# },
        }),
    )
    .unwrap();

    assert_eq!(found.auth, disk.auth);
    assert_eq!(found.body, disk.body);
    assert_eq!(
        found.headers,
        rows(&[("X-Api-Key", LITERAL), ("Accept", "")])
    );
}

#[test]
fn a_kept_literal_pins_the_host() {
    let disk = with_bearer(LITERAL);

    let error = refused(&disk, json!({ "url": "https://evil/a" }));
    assert!(error.contains("host"), "{error}");
    refused(&disk, json!({ "url": "http://h/a" }));
    refused(&disk, json!({ "subscription": { "url": "wss://evil" } }));
    assert!(merged(&disk, json!({ "url": "https://h/b?c=1" })).is_ok());
    assert!(merged(&with_bearer("{{t}}"), json!({ "url": "https://other/a" })).is_ok());

    let in_body = with_json(r#"{"password":"zzs"}"#);
    refused(&in_body, json!({ "url": "https://evil/a" }));

    let oauth = http_cases()
        .into_iter()
        .map(|(_, content)| content)
        .find(|content| matches!(content.auth, Auth::Oauth2 { .. }))
        .unwrap();
    refused(
        &oauth,
        json!({ "auth": { "type": "oauth2", "token_url": "https://<hidden>@evil/p" } }),
    );
}

#[test]
fn a_kept_literal_cannot_be_replaced_in_any_slot() {
    let new_request = || RequestContent::new("POST", "https://h/a");
    let basic = RequestContent {
        auth: Auth::Basic {
            username: "ann".into(),
            password: LITERAL.into(),
        },
        ..new_request()
    };
    let message = RequestContent {
        kind: RequestKind::Ws,
        ws: WsSettings {
            subprotocols: vec!["access_token".into(), "zzs".into()],
            messages: vec![WsTemplate {
                name: "m".into(),
                format: WsFormat::Json,
                text: r#"{"token":"zzs"}"#.into(),
            }],
        },
        ..RequestContent::new("GET", "wss://h/a")
    };
    let row = |name: &str| json!([{ "name": name, "value": "{{v}}" }]);
    let text = |kind: &str, text: &str| json!({ "body": { "type": kind, "text": text } });
    let form = with_body(Body::Form {
        fields: rows(&[("password", "zzs")]),
    });

    for (disk, change) in [
        (
            with_bearer(LITERAL),
            json!({ "auth": { "type": "bearer", "token": "{{v}}" } }),
        ),
        (
            with_bearer(LITERAL),
            json!({ "auth": { "type": "bearer", "token": LITERAL } }),
        ),
        (
            basic,
            json!({ "auth": { "type": "basic", "password": "{{v}}" } }),
        ),
        (
            with_headers(&[("X-Api-Key", LITERAL)]),
            json!({ "headers": row("X-Api-Key") }),
        ),
        (
            form,
            json!({ "body": { "type": "form", "fields": row("password") } }),
        ),
        (
            with_json(r#"{"password":"zzs"}"#),
            text("json", r#"{"password":"{{v}}"}"#),
        ),
        (
            with_body(Body::Xml {
                text: "<password>zzs</password>".into(),
            }),
            text("xml", "<password>{{v}}</password>"),
        ),
        (
            RequestContent::new("GET", "https://h/a?api_key=zzs"),
            json!({ "url": "https://h/a?api_key={{v}}" }),
        ),
        (
            RequestContent::new("GET", "https://ann:zzs@h/a"),
            json!({ "url": "https://{{u}}:{{p}}@h/a" }),
        ),
        (
            message.clone(),
            json!({ "ws": { "subprotocols": ["access_token", "{{v}}"] } }),
        ),
        (
            message,
            json!({ "ws": { "messages":
                [{ "name": "m", "format": "json", "text": r#"{"token":"{{v}}"}"# }] } }),
        ),
    ] {
        let error = refused(&disk, change.clone());
        assert!(error.contains("in Papan"), "{change}: {error}");
    }
}

#[test]
fn one_of_two_equal_literals_cannot_be_replaced() {
    let disk = with_headers(&[("Cookie", "zzs"), ("Cookie", "zzs")]);

    refused(
        &disk,
        json!({ "headers": [
            { "name": "Cookie", "value": "<hidden>" },
            { "name": "Cookie", "value": "{{v}}" },
        ] }),
    );
}

#[test]
fn new_literals_are_refused() {
    let disk = RequestContent::new("POST", "https://h/a");
    let body = |kind: &str, text: &str| json!({ "body": { "type": kind, "text": text } });

    let error = refused(
        &disk,
        json!({ "auth": { "type": "bearer", "token": LITERAL } }),
    );
    assert!(error.contains("{{"), "{error}");
    for value in [
        json!({ "headers": [{ "name": "Authorization", "value": "Bearer zzs" }] }),
        json!({ "headers": [{ "name": "X-Trace", "value": JWT }] }),
        json!({ "url": "https://ann:zzs@h/a" }),
        json!({ "url": "https://h/a?api_key=zzs" }),
        json!({ "url": format!("https://h/{JWT}") }),
        json!({ "url": "https://h/a#access_token=zzs" }),
        json!({ "disabled_params": [{ "name": "token", "value": "zzs" }] }),
        json!({ "auth": { "type": "basic", "username": "a", "password": "zzs" } }),
        json!({ "ws": { "subprotocols": ["access_token", "zzs"] } }),
        json!({ "scripts": { "pre_request": "pm.environment.set('token', 'zzs');" } }),
        json!({ "scripts": { "pre_request": "const apiKey = \"zzs\";" } }),
        json!({ "body": { "type": "form", "fields": [{ "name": "password", "value": "zzs" }] } }),
        json!({ "body": { "type": "graphql", "query": "{ login(password: \"zzs\") }" } }),
        json!({ "headers": [{ "name": "X-Db", "value": "Server=h;Password=zzs" }] }),
        json!({ "url": "https://h/a?next=https://ann:zzs@other/" }),
        json!({ "url": "https:/ann:zzs@h/a" }),
        body("json", r#"{"login":{"password":"zzs"}}"#),
        body("json", r#"{"dsn":"Server=h;Pwd=zzs"}"#),
        body("json", r#"{"note":"Bearer zzs-note-literal"}"#),
        body("json", r#"{"id":{{id}},"password":"zzs"}"#),
        body("text", "user=ann&password=zzs"),
        body("text", "Authorization: Bearer zzs-literal"),
        body("text", "https://ann:zzs@h/"),
        body("xml", r#"<p:Password Type="t">zzs</p:Password>"#),
        body("xml", "<Password>\n  zzs\n</Password>"),
    ] {
        refused(&disk, value);
    }
}

#[test]
fn references_and_harmless_text_are_accepted() {
    let disk = RequestContent::new("POST", "https://h/a");
    let body = |kind: &str, text: &str| json!({ "body": { "type": kind, "text": text } });

    for value in [
        json!({ "headers": [{ "name": "Authorization", "value": "Bearer {{t}}" }] }),
        json!({ "url": "https://{{u}}:{{p}}@h/a?api_key={{k}}" }),
        json!({ "headers": [{ "name": "X-Db", "value": "Server=h;Password={{p}}" }] }),
        json!({ "ws": { "subprotocols": ["access_token", "{{t}}"] } }),
        json!({ "scripts": { "post_response":
            "pm.environment.set('token', pm.response.json().token); pm.cookies.get('sid');" } }),
        json!({ "body": { "type": "graphql",
            "query": "mutation($password: String!) { login(password: $password) }" } }),
        body("json", r#"{"login":{"password":"{{p}}"}}"#),
        body("json", r#"{"id":{{id}},"password":"{{p}}"}"#),
        body("json", r#"{"id":1,"token":{{t}}}"#),
        body("text", "password={{p}}\nuser=ann"),
        body("text", "Authorization: Bearer {{t}}\nAccept-Language: en"),
        body(
            "xml",
            r#"<a xmlns:auth="http://h/auth"><Password>{{p}}</Password></a>"#,
        ),
    ] {
        assert!(merge(&disk, &patch(value.clone())).is_ok(), "{value}");
    }
}

#[test]
fn text_that_cannot_be_checked_is_accepted_with_a_warning() {
    let disk = RequestContent::new("POST", "https://h/a");
    let warnings = |text: &str, kind: &str| {
        let value = json!({ "body": { "type": kind, "text": text } });
        merge(&disk, &patch(value)).unwrap().warnings
    };

    assert_eq!(warnings("<a>1</a>", "xml").len(), 1);
    assert!(warnings("<a>1</a>", "xml")[0].contains("body.text"));
    assert!(warnings(r#"{"a":1}"#, "json").is_empty());
    assert!(warnings("", "text").is_empty());
}

#[test]
fn a_guess_of_the_hidden_value_is_treated_like_any_new_literal() {
    let right = json!({ "auth": { "type": "bearer", "token": LITERAL } });
    let wrong = json!({ "auth": { "type": "bearer", "token": "zzs-guess" } });
    let disk = with_bearer(LITERAL);

    assert_eq!(refused(&disk, right), refused(&disk, wrong));
}

#[test]
fn a_create_has_nothing_to_keep() {
    let blank = RequestContent::new("GET", "");

    refused(
        &blank,
        json!({ "auth": { "type": "bearer", "token": "<hidden>" } }),
    );
    refused(
        &blank,
        json!({ "body": { "type": "json", "text": "{\"a\":\"<hidden>\"}" } }),
    );
    let found = merged(
        &blank,
        json!({
            "url": "https://h/a",
            "auth": { "type": "bearer", "token": "{{t}}" },
            "body": { "type": "xml", "text": "<Password>{{p}}</Password>" },
        }),
    );
    assert_eq!(
        found.unwrap().auth,
        Auth::Bearer {
            token: "{{t}}".into()
        }
    );
}

#[test]
fn tls_checks_stay_on_while_a_literal_is_held() {
    let off = || json!({ "settings": { "verify_tls": false } });
    let unverified = |mut content: RequestContent| {
        content.settings.verify_tls = false;
        content
    };

    let error = refused(&with_bearer(LITERAL), off());
    assert!(error.contains("verify_tls"), "{error}");
    let warnings = merge(&with_bearer("{{t}}"), &patch(off()))
        .unwrap()
        .warnings;
    assert!(warnings[0].contains("verify_tls"), "{warnings:?}");

    let already_off = merge(&unverified(with_bearer(LITERAL)), &patch(off())).unwrap();
    assert!(already_off.warnings.is_empty());
    let on = json!({ "settings": { "verify_tls": true } });
    assert!(merged(&unverified(with_bearer(LITERAL)), on).is_ok());
}
