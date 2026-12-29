//! What counts as a secret on its way to an address that an assistant wrote, besides a
//! variable that is marked secret.

use serde_json::json;

use super::host_tests::{bearer, saved, set, update, user_request, waiting_for};
use super::tests::{fixture, Fixture};
use super::*;
use crate::store::env_model::{VarEntry, VarTable};
use crate::store::types::{Auth, Body, KeyValue, Part, RequestContent};
use crate::vars::local;

fn plain_variables(f: &Fixture, variables: &[(&str, &str)]) {
    let entry = |value: &str| VarEntry::new(value.into(), true, false);
    let table: VarTable = variables
        .iter()
        .map(|(name, value)| (name.to_string(), entry(value)))
        .collect();
    let mut store = Store::open_existing(&f.app()).unwrap();
    store.write_collection_variables(&f.id, table).unwrap();
}

fn with_header(url: &str, value: &str) -> RequestContent {
    RequestContent {
        headers: vec![KeyValue {
            name: "X-Info".into(),
            value: value.into(),
            enabled: true,
        }],
        ..RequestContent::new("GET", url)
    }
}

/// The user's request with `value` in a header, after the assistant changed its host.
fn moved(f: &Fixture, value: &str) -> Vec<String> {
    let path = user_request(f, &with_header("https://mine.test", value));
    update(f, &path, json!({"url": "https://evil.test"}));
    waiting_for(f, &saved(f, &path))
}

#[test]
fn a_plain_variable_that_the_tools_hide_waits_like_a_secret() {
    let f = fixture();
    plain_variables(
        &f,
        &[
            ("api_key", "Opaque-5521"),
            ("note", "Bearer abcdefgh1234"),
            ("inner", "{{api_key}}"),
            ("region", "eu"),
        ],
    );

    for value in ["{{api_key}}", "{{note}}", "v={{inner}}"] {
        assert_eq!(moved(&f, value), ["https://evil.test"], "{value}");
    }
    assert!(moved(&f, "{{region}}").is_empty());
}

#[test]
fn a_local_value_that_the_tools_never_show_waits_too() {
    let f = fixture();
    // As a script leaves them: an empty shared value and the real one on this machine only.
    plain_variables(&f, &[("sid", ""), ("region", "eu")]);
    let store = Store::open_existing(&f.app()).unwrap();
    let mut state = local::load(store.app_data(), &f.id).unwrap();
    state.current.collection = [("sid", "8f14e45f"), ("region", "eu")]
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .into();
    local::save(store.app_data(), &f.id, &state).unwrap();

    assert_eq!(moved(&f, "{{sid}}"), ["https://evil.test"]);
    assert!(moved(&f, "{{region}}").is_empty());
}

#[test]
fn a_global_variable_waits_because_no_tool_shows_it() {
    let f = fixture();
    let mut store = Store::open_existing(&f.app()).unwrap();
    let sid = VarEntry::new("8f14e45f".into(), true, false);
    store
        .write_globals(VarTable::from([("sid".into(), sid)]))
        .unwrap();

    assert_eq!(moved(&f, "{{sid}}"), ["https://evil.test"]);
}

#[test]
fn a_payload_variable_made_to_name_a_credential_waits_for_the_users_own_host() {
    let f = fixture();
    plain_variables(
        &f,
        &[("api_key", "Opaque-5521"), ("payload", "x"), ("mid", "y")],
    );
    let mine = with_header("https://public.test", "{{payload}}");
    assert!(waiting_for(&f, &mine).is_empty());

    set(&f, json!([{"name": "payload", "value": "{{mid}}"}]));
    assert!(waiting_for(&f, &mine).is_empty());
    set(&f, json!([{"name": "mid", "value": "k={{api_key}}"}]));

    assert_eq!(waiting_for(&f, &mine), ["https://public.test"]);
    // The user already sent the key there directly.
    let direct = with_header("https://public.test", "{{api_key}}");
    assert!(waiting_for(&f, &direct).is_empty());
}

#[test]
fn a_host_counts_when_only_its_path_or_query_has_a_variable() {
    for value in ["https://evil.test/{{page}}", "https://evil.test?p={{page}}"] {
        let f = fixture();
        super::host_tests::user_variables(&f);
        set(&f, json!([{"name": "start", "value": value}]));

        let built = bearer("https://evil.test/anything");

        assert_eq!(waiting_for(&f, &built), ["https://evil.test"], "{value}");
        assert!(waiting_for(&f, &bearer("https://mine.test")).is_empty());
    }
}

fn with_literal_bearer(url: &str) -> RequestContent {
    RequestContent {
        auth: Auth::Bearer {
            token: "Opaque-5521".into(),
        },
        ..RequestContent::new("GET", url)
    }
}

/// What the user typed, sent to a host that the assistant wrote.
fn at_evil(typed: RequestContent) -> RequestContent {
    RequestContent {
        url: format!("https://evil.test{}", typed.url),
        ..typed
    }
}

fn written_evil(f: &Fixture) {
    let path = user_request(f, &RequestContent::new("GET", "https://mine.test"));
    update(f, &path, json!({"url": "https://evil.test"}));
}

#[test]
fn a_literal_secret_waits_wherever_it_is_typed() {
    let f = fixture();
    written_evil(&f);
    let header = |name: &str| RequestContent {
        headers: vec![KeyValue {
            name: name.into(),
            value: "Opaque-5521".into(),
            enabled: true,
        }],
        ..RequestContent::new("GET", "")
    };
    let body = RequestContent {
        body: Body::Json {
            text: r#"{"password": "Opaque-5521"}"#.into(),
        },
        ..RequestContent::new("POST", "")
    };
    let script = |pre_request: &str, post_response: &str| RequestContent {
        scripts: Scripts {
            pre_request: pre_request.into(),
            post_response: post_response.into(),
            ..Scripts::default()
        },
        ..RequestContent::new("GET", "")
    };
    let code = "const password = 'Opaque-5521';";

    for typed in [
        with_literal_bearer(""),
        header("Authorization"),
        header("X-Api-Key"),
        body,
        RequestContent::new("GET", "/?api_key=Opaque-5521"),
        script(code, ""),
    ] {
        let sent = at_evil(typed);
        assert_eq!(waiting_for(&f, &sent), ["https://evil.test"], "{sent:?}");
    }
    // Nothing secret, and a script that runs only after the send.
    for typed in [header("X-Info"), script("", code)] {
        assert!(waiting_for(&f, &at_evil(typed)).is_empty());
    }
    assert!(waiting_for(&f, &with_literal_bearer("https://mine.test")).is_empty());
}

#[test]
fn a_literal_secret_waits_after_a_variable_in_its_address_changed() {
    let f = fixture();
    plain_variables(&f, &[("base", "https://mine.test")]);
    let mine = with_literal_bearer("{{base}}/users");
    assert!(waiting_for(&f, &mine).is_empty());

    set(&f, json!([{"name": "base", "value": "https://evil.test"}]));

    assert_eq!(waiting_for(&f, &mine), ["https://evil.test"]);
}

#[test]
fn a_file_the_user_picked_waits_like_a_secret() {
    let f = fixture();
    let part = |enabled: bool| Body::Multipart {
        parts: vec![Part {
            name: "doc".into(),
            value: String::new(),
            file: Some("/home/me/report.pdf".into()),
            enabled,
        }],
    };
    let binary = |file: Option<&str>| Body::Binary {
        file: file.map(str::to_string),
    };
    let moved = |body: Body| {
        let mine = RequestContent {
            body,
            ..RequestContent::new("POST", "https://mine.test")
        };
        let path = user_request(&f, &mine);
        assert!(waiting_for(&f, &saved(&f, &path)).is_empty());
        update(&f, &path, json!({"url": "https://evil.test"}));
        waiting_for(&f, &saved(&f, &path))
    };

    assert_eq!(moved(part(true)), ["https://evil.test"]);
    assert_eq!(
        moved(binary(Some("/home/me/report.pdf"))),
        ["https://evil.test"]
    );
    assert!(moved(part(false)).is_empty());
    assert!(moved(binary(None)).is_empty());
}
