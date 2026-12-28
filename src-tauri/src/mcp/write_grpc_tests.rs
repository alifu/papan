//! Create and update of gRPC requests (plan 14b, step 10).

use serde_json::json;

use super::kinds_tests::{create, file, get, refused, saved, sends_back, update, PASSWORD};
use super::tests::{args, fixture};
use super::*;
use crate::mcp::write_env::set_variables;

const PATH: &str = "r.http.yaml";
const TRACE: &str = "enpzLXRyYWNl";

/// A gRPC request as the user saved it: `rest` are more lines of its file.
fn grpc(rest: &str) -> String {
    format!("kind: grpc\nmethod: POST\nname: R\nurl: 'https://h:443'\n{rest}")
}

fn hidden_message() -> String {
    grpc(&format!(
        "grpc: {{source: protos, protos: [a.proto], service: a.A, method: Get, \
         message: '{{\"password\": \"{PASSWORD}\", \"page\": 1}}'}}\n"
    ))
}

#[test]
fn grpc_is_created_and_partly_updated() {
    let f = fixture();
    let made = create(
        &f,
        "grpc",
        json!({
            "url": "{{grpc_url}}",
            "headers": [{"name": "x-tenant", "value": "acme"}],
            "auth": {"type": "bearer", "token": "{{token}}"},
            "grpc": {"source": "protos", "protos": ["a.proto"], "service": "a.A",
                     "method": "Get", "message": "{\"id\": \"{{id}}\"}"}
        }),
    )
    .unwrap();
    let path = made["path"].as_str().unwrap();

    update(
        &f,
        path,
        json!({"grpc": {"method": "List", "deadline_ms": 500}}),
    )
    .unwrap();

    let content = get(&f, path)["content"].clone();
    assert_eq!(content["method"], "POST");
    assert_eq!(content["headers"][0]["value"], "acme");
    assert_eq!(content["grpc"]["protos"], json!(["a.proto"]));
    assert_eq!(content["grpc"]["method"], "List");
    let message = content["grpc"]["message"].as_str().unwrap();
    assert!(message.contains("{{id}}"), "{message}");
    assert_eq!(content["grpc"]["deadline_ms"], 500);
    sends_back(&f, path);
}

#[test]
fn reflection_needs_no_protos() {
    let f = fixture();

    let made = create(
        &f,
        "grpc",
        json!({"url": "http://localhost:50051",
               "grpc": {"source": "reflection", "service": "a.A", "method": "Get"}}),
    )
    .unwrap();

    let content = get(&f, made["path"].as_str().unwrap())["content"].clone();
    assert_eq!(content["grpc"]["source"], "reflection");
    assert!(!f.dir.path().join("demo/protos").exists());
}

#[test]
fn sections_of_another_kind_and_bad_values_are_refused() {
    let f = fixture();
    for content in [
        json!({"scripts": {"pre_request": "1"}}),
        json!({"ws": {"subprotocols": ["chat"]}}),
        json!({"subscription": {"url": "wss://h"}}),
        json!({"soap": {"action": "urn:X"}}),
        json!({"body": {"type": "json", "text": "{}"}}),
        json!({"method": "GET"}),
        json!({"url": "https://h/path"}),
        json!({"grpc": {"protos": ["../a.proto"]}}),
        json!({"grpc": {"import_paths": ["/etc"]}}),
        json!({"headers": [{"name": "x-trace-bin", "value": "not base64!"}]}),
    ] {
        assert!(create(&f, "grpc", content.clone()).is_err(), "{content}");
    }
    let grpc = json!({"grpc": {"service": "a.A"}});
    assert!(create(&f, "http", grpc).is_err());
    let tree = read::list_collections(&f.app()).unwrap();
    assert_eq!(tree[0]["children"], json!([]));
}

#[test]
fn hidden_metadata_is_kept_and_binary_metadata_too() {
    let f = fixture();
    let rows = format!(
        "headers:\n  - {{name: x-trace-bin, value: {TRACE}}}\n  \
         - {{name: x-api-key, value: {PASSWORD}}}\n  - {{name: x-tenant, value: acme}}\n"
    );
    saved(&f, PATH, &grpc(&rows));
    let shown = get(&f, PATH)["content"].clone();
    assert_eq!(shown["headers"][0]["value"], "<hidden>");
    assert_eq!(shown["headers"][1]["value"], "<hidden>");
    sends_back(&f, PATH);

    update(
        &f,
        PATH,
        json!({"headers": [
            {"name": "x-tenant", "value": "other"},
            {"name": "x-api-key", "value": "<hidden>"},
            {"name": "x-trace-bin", "value": "<hidden>"}
        ]}),
    )
    .unwrap();

    let after = file(&f, PATH);
    assert!(after.contains(TRACE) && after.contains(PASSWORD), "{after}");
    assert!(
        after.contains("other") && !after.contains("<hidden>"),
        "{after}"
    );
    for headers in [
        json!([{"name": "x-api-key", "value": "<hidden>"}]),
        json!([{"name": "x-api-key", "value": "<hidden>"},
               {"name": "x-trace-bin", "value": "{{trace}}"}]),
        json!([{"name": "x-api-key", "value": "<hidden>"},
               {"name": "x-trace-bin", "value": "<hidden>"},
               {"name": "y-bin", "value": "<hidden>"}]),
    ] {
        refused(&f, PATH, json!({ "headers": headers }));
    }
}

#[test]
fn a_new_literal_in_metadata_is_refused() {
    let f = fixture();
    for (name, value) in [("x-api-key", "zzs"), ("x-trace-bin", TRACE)] {
        let row = |value: &str| json!({"headers": [{"name": name, "value": value}]});

        assert!(create(&f, "grpc", row(value)).is_err(), "{name}");
    }
    create(
        &f,
        "grpc",
        json!({"headers": [{"name": "x-trace-bin", "value": "{{trace}}"}]}),
    )
    .unwrap();
}

#[test]
fn a_hidden_literal_pins_the_server() {
    let f = fixture();
    saved(
        &f,
        PATH,
        &grpc(&format!(
            "headers: [{{name: x-trace-bin, value: {TRACE}}}]\n"
        )),
    );
    for url in ["https://evil:443", "http://h:443", "https://h:444", "{{u}}"] {
        let message = refused(&f, PATH, json!({ "url": url }));
        assert!(message.contains("host"), "{message}");
    }
    refused(&f, PATH, json!({"settings": {"verify_tls": false}}));
}

#[test]
fn a_variable_cannot_move_the_server_of_a_hidden_literal() {
    let f = fixture();
    let set = |value: &str| {
        set_variables(
            &f.app(),
            args(json!({"collection_id": f.id, "variables": [{"name": "u", "value": value}]})),
        )
    };
    set("https://h:443").unwrap();
    saved(
        &f,
        PATH,
        &hidden_message().replace("'https://h:443'", "'{{u}}'"),
    );

    let error = set("https://evil:443").unwrap_err();

    assert!(error.message.contains(PATH), "{error}");
}

#[test]
fn a_hidden_message_value_keeps_its_definitions() {
    let f = fixture();
    saved(&f, PATH, &hidden_message());
    sends_back(&f, PATH);

    update(
        &f,
        PATH,
        json!({"grpc": {"method": "List", "protos": ["a.proto"],
                        "message": "{\"password\": \"<hidden>\", \"page\": 2}"}}),
    )
    .unwrap();

    assert!(file(&f, PATH).contains(PASSWORD));
    for grpc in [
        json!({"protos": ["b.proto"]}),
        json!({"import_paths": ["other"]}),
        json!({"source": "reflection"}),
    ] {
        let message = refused(&f, PATH, json!({ "grpc": grpc }));
        assert!(message.contains("grpc.protos"), "{message}");
    }
    refused(
        &f,
        PATH,
        json!({"grpc": {"message": "{\"name\": \"<hidden>\"}"}}),
    );
}
