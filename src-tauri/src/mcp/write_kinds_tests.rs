//! Create and update of GraphQL, SOAP and WebSocket requests (plan 14b, step 9).

use std::fs;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use super::*;
use crate::error::AppError;

pub(super) const PASSWORD: &str = "zzs-pass";

pub(super) fn create(f: &Fixture, kind: &str, content: Value) -> Result<Value, AppError> {
    create_request(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "R", "kind": kind, "content": content})),
    )
}

pub(super) fn get(f: &Fixture, path: &str) -> Value {
    read::get_request(&f.app(), &f.id, path).unwrap()
}

pub(super) fn update(f: &Fixture, path: &str, content: Value) -> Result<Value, AppError> {
    let revision = get(f, path)["revision"].clone();
    update_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "path": path, "revision": revision, "content": content
        })),
    )
}

pub(super) fn file(f: &Fixture, path: &str) -> String {
    fs::read_to_string(f.dir.path().join("demo/requests").join(path)).unwrap()
}

/// A request file as the user saved it, holding a literal.
pub(super) fn saved(f: &Fixture, path: &str, yaml: &str) {
    fs::write(f.dir.path().join("demo/requests").join(path), yaml).unwrap();
}

/// What `get_request` shows can be sent back without changing the file.
pub(super) fn sends_back(f: &Fixture, path: &str) {
    let before = file(f, path);
    update(f, path, get(f, path)["content"].clone()).unwrap();
    assert_eq!(file(f, path), before);
}

pub(super) fn refused(f: &Fixture, path: &str, content: Value) -> String {
    let before = file(f, path);
    let error = update(f, path, content.clone()).expect_err(&content.to_string());
    assert!(!error.to_string().contains("zzs"), "{error}");
    assert_eq!(file(f, path), before);
    error.message
}

#[test]
fn graphql_is_created_and_partly_updated() {
    let f = fixture();
    let made = create(
        &f,
        "graphql",
        json!({
            "url": "{{base}}/graphql",
            "body": {"type": "graphql", "query": "query One { me }", "variables": "{\"id\": 1}"},
            "subscription": {"url": "{{ws}}/graphql", "init_payload": "{\"room\": \"a\"}"}
        }),
    )
    .unwrap();
    let path = made["path"].as_str().unwrap();

    update(
        &f,
        path,
        json!({"body": {"type": "graphql", "operation_name": "One"},
               "subscription": {"init_payload": "{\"room\": \"b\"}"}}),
    )
    .unwrap();

    let content = get(&f, path)["content"].clone();
    assert_eq!(content["method"], "POST");
    assert_eq!(content["body"]["query"], "query One { me }");
    assert_eq!(content["body"]["operation_name"], "One");
    assert_eq!(content["subscription"]["url"], "{{ws}}/graphql");
    assert!(file(&f, path).contains("room"));
    sends_back(&f, path);
}

#[test]
fn graphql_keeps_hidden_variables_and_init_payload() {
    let f = fixture();
    saved(
        &f,
        "r.http.yaml",
        &format!(
            "kind: graphql\nmethod: POST\nname: R\nurl: 'https://h/g'\n\
             body: {{type: graphql, query: 'query {{ me }}', \
             variables: '{{\"password\": \"{PASSWORD}\", \"page\": 1}}'}}\n\
             subscription: {{url: 'wss://h/g', \
             init_payload: '{{\"token\": \"{PASSWORD}\", \"room\": \"a\"}}'}}\n"
        ),
    );

    update(
        &f,
        "r.http.yaml",
        json!({"body": {"type": "graphql", "variables": "{\"password\": \"<hidden>\", \"page\": 2}"},
               "subscription": {"init_payload": "{\"token\": \"<hidden>\", \"room\": \"b\"}"}}),
    )
    .unwrap();

    let after = file(&f, "r.http.yaml");
    assert_eq!(after.matches(PASSWORD).count(), 2, "{after}");
    assert!(!after.contains("<hidden>"), "{after}");
    refused(
        &f,
        "r.http.yaml",
        json!({"subscription": {"init_payload": "{\"token\": \"{{t}}\"}"}}),
    );
    refused(
        &f,
        "r.http.yaml",
        json!({"subscription": {"url": "wss://evil/g"}}),
    );
}

#[test]
fn soap_is_created_and_partly_updated() {
    let f = fixture();
    let made = create(
        &f,
        "soap",
        json!({
            "url": "https://h/soap",
            "body": {"type": "xml", "text": "<Envelope/>"},
            "soap": {"version": "1.2", "action": "urn:Get",
                     "wsdl": {"url": "https://h/soap?wsdl", "operation": "Get"}}
        }),
    )
    .unwrap();
    let path = made["path"].as_str().unwrap();

    update(&f, path, json!({"soap": {"action": "urn:List"}})).unwrap();

    let content = get(&f, path)["content"].clone();
    assert_eq!(content["soap"]["version"], "1.2");
    assert_eq!(content["soap"]["action"], "urn:List");
    assert_eq!(content["soap"]["wsdl"]["operation"], "Get");
    assert_eq!(content["body"]["text"], "<Envelope/>");
    sends_back(&f, path);
}

#[test]
fn soap_keeps_a_hidden_envelope_and_pins_the_wsdl_host() {
    let f = fixture();
    saved(
        &f,
        "r.http.yaml",
        &format!(
            "kind: soap\nmethod: POST\nname: R\nurl: 'https://h/soap'\n\
             body: {{type: xml, text: '<Password>{PASSWORD}</Password>'}}\n\
             soap: {{wsdl: {{url: 'https://ann:{PASSWORD}@h/soap?wsdl'}}}}\n"
        ),
    );
    let shown = get(&f, "r.http.yaml")["content"].clone();
    assert!(!shown.to_string().contains("zzs"), "{shown}");
    sends_back(&f, "r.http.yaml");

    refused(
        &f,
        "r.http.yaml",
        json!({"body": {"type": "xml", "text": "<Password>{{p}}</Password>"}}),
    );
    refused(
        &f,
        "r.http.yaml",
        json!({"soap": {"wsdl": {"url": "https://ann:<hidden>@evil/soap?wsdl"}}}),
    );
}

#[test]
fn soap_pins_a_plain_wsdl_host_while_the_envelope_is_hidden() {
    let f = fixture();
    saved(
        &f,
        "r.http.yaml",
        &format!(
            "kind: soap\nmethod: POST\nname: R\nurl: 'https://h/soap'\n\
             body: {{type: xml, text: '<Password>{PASSWORD}</Password>'}}\n\
             soap: {{wsdl: {{url: 'https://h/soap?wsdl'}}}}\n"
        ),
    );

    let message = refused(
        &f,
        "r.http.yaml",
        json!({"soap": {"wsdl": {"url": "https://evil/soap?wsdl"}}}),
    );

    assert!(message.contains("host"), "{message}");
    update(
        &f,
        "r.http.yaml",
        json!({"soap": {"wsdl": {"url": "https://h/v2?wsdl"}}}),
    )
    .unwrap();
}

#[test]
fn a_websocket_is_created_and_partly_updated() {
    let f = fixture();
    let made = create(
        &f,
        "ws",
        json!({
            "url": "wss://h/live",
            "ws": {"subprotocols": ["chat"],
                   "messages": [{"name": "hi", "format": "json", "text": "{\"a\": 1}"}]}
        }),
    )
    .unwrap();
    let path = made["path"].as_str().unwrap();

    update(&f, path, json!({"ws": {"subprotocols": ["chat", "v2"]}})).unwrap();

    let content = get(&f, path)["content"].clone();
    assert_eq!(content["method"], "GET");
    assert_eq!(content["ws"]["subprotocols"], json!(["chat", "v2"]));
    assert_eq!(content["ws"]["messages"][0]["name"], "hi");
    sends_back(&f, path);
}

#[test]
fn a_websocket_keeps_hidden_messages() {
    let f = fixture();
    saved(
        &f,
        "r.http.yaml",
        &format!(
            "kind: ws\nmethod: GET\nname: R\nurl: 'wss://h/live'\n\
             ws: {{messages: [{{name: login, format: json, \
             text: '{{\"password\": \"{PASSWORD}\"}}'}}]}}\n"
        ),
    );
    sends_back(&f, "r.http.yaml");

    update(
        &f,
        "r.http.yaml",
        json!({"ws": {"messages": [
            {"name": "login", "format": "json", "text": "{\"password\": \"<hidden>\", \"v\": 2}"}
        ]}}),
    )
    .unwrap();

    assert!(file(&f, "r.http.yaml").contains(PASSWORD));
    refused(&f, "r.http.yaml", json!({"ws": {"messages": []}}));
    refused(&f, "r.http.yaml", json!({"url": "wss://evil/live"}));
}

#[test]
fn a_section_of_another_kind_is_refused() {
    let f = fixture();
    let soap = json!({"soap": {"action": "urn:X"}});
    let ws = json!({"ws": {"subprotocols": ["chat"]}});
    let subscription = json!({"subscription": {"url": "wss://h"}});
    for (kind, section) in [
        ("graphql", &soap),
        ("graphql", &ws),
        ("soap", &ws),
        ("soap", &subscription),
        ("ws", &soap),
        ("ws", &subscription),
        ("ws", &json!({"body": {"type": "json", "text": "{}"}})),
        ("ws", &json!({"scripts": {"pre_request": "1"}})),
        ("http", &subscription),
    ] {
        assert!(
            create(&f, kind, section.clone()).is_err(),
            "{kind} {section}"
        );
    }
    let tree = read::list_collections(&f.app()).unwrap();
    assert_eq!(tree[0]["children"], json!([]));
}
