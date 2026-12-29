//! `compare_endpoints` on a collection on disk.

use std::fs;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::*;

struct Fixture {
    dir: TempDir,
    id: String,
}

impl Fixture {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let mut store = Store::new(&dir.path().join("app")).unwrap();
        let tree = store.create_collection(dir.path(), "Demo").unwrap();
        Self {
            dir,
            id: tree.collection.id,
        }
    }

    fn save(self, file: &str, yaml: &str) -> Self {
        let requests = self.dir.path().join("demo/requests");
        fs::create_dir_all(&requests).unwrap();
        let text = format!("name: {file}\n{yaml}");
        fs::write(requests.join(format!("{file}.http.yaml")), text).unwrap();
        self
    }

    fn http(self, file: &str, method: &str, url: &str) -> Self {
        self.save(
            file,
            &format!("kind: http\nmethod: {method}\nurl: '{url}'\n"),
        )
    }

    fn try_compare(&self, kinds: Value, endpoints: Value) -> Result<Value, AppError> {
        let args = json!({ "collection_id": self.id, "kinds": kinds, "endpoints": endpoints });
        let app = self.dir.path().join("app");
        compare_endpoints(&app, serde_json::from_value(args).unwrap())
    }

    /// The outcome in short: `matched`, `new`, `not_found`, `ambiguous`, `not_checked`.
    fn compare(&self, kinds: Value, endpoints: Value) -> [Vec<String>; 5] {
        short(&self.try_compare(kinds, endpoints).unwrap())
    }

    fn compare_http(&self, routes: &[(&str, &str)]) -> [Vec<String>; 5] {
        let endpoint = |(method, path): &(&str, &str)| json!({ "kind": "http", "method": method, "path": path });
        let endpoints: Vec<Value> = routes.iter().map(endpoint).collect();
        self.compare(json!(["http"]), json!(endpoints))
    }
}

fn short(report: &Value) -> [Vec<String>; 5] {
    let text = |value: &Value| value.as_str().unwrap().to_string();
    let list = |key: &str, show: &dyn Fn(&Value) -> String| {
        let mut shown: Vec<String> = report[key].as_array().unwrap().iter().map(show).collect();
        shown.sort();
        shown
    };
    let names = |value: &Value, key: &str| {
        let all = value.as_array().unwrap().iter();
        all.map(|v| text(&v[key])).collect::<Vec<_>>().join("+")
    };
    [
        list("matched", &|m| {
            format!(
                "{} = {}",
                text(&m["request"]["name"]),
                text(&m["endpoint"]["call"])
            )
        }),
        list("new", &|e| text(&e["call"])),
        list("not_found", &|r| text(&r["name"])),
        list("ambiguous", &|a| {
            format!(
                "{} ? {}",
                names(&a["requests"], "name"),
                names(&a["endpoints"], "call")
            )
        }),
        list("not_checked", &|n| text(&n["path"])),
    ]
}

fn expected(parts: [&[&str]; 5]) -> [Vec<String>; 5] {
    parts.map(|part| part.iter().map(|text| text.to_string()).collect())
}

#[test]
fn sorts_http_requests_into_matched_new_and_not_found() {
    let f = Fixture::new()
        .http("get", "GET", "{{base_url}}/users/{{id}}?full=1")
        .http("add", "POST", "https://api.test/users")
        .http("old", "GET", "{{base_url}}/orders");

    let found = f.compare_http(&[
        ("get", "/users/:user_id"),
        ("GET", "/users/{id}"),
        ("POST", "/users"),
        ("DELETE", "/users/{id}"),
    ]);

    assert_eq!(
        found,
        expected([
            &["add = POST /users", "get = get /users/:user_id"],
            &["DELETE /users/{id}"],
            &["old"],
            &[],
            &[],
        ])
    );
}

#[test]
fn changes_no_file_and_asks_to_show_the_removal_list() {
    let f = Fixture::new().http("old", "GET", "{{base_url}}/orders");
    let file = f.dir.path().join("demo/requests/old.http.yaml");
    let before = fs::read(&file).unwrap();
    let report = f
        .try_compare(json!(["http"]), json!([{"kind": "http", "path": "/users"}]))
        .unwrap();

    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(report["not_found"][0]["path"], "old.http.yaml");
    assert_eq!(report["not_found"][0]["call"], "GET {{base_url}}/orders");
    assert!(report["note"].as_str().unwrap().contains("approval"));
}

#[test]
fn reports_what_it_would_have_to_guess() {
    let f = Fixture::new()
        .http("example", "GET", "{{b}}/users/123")
        .http("login-bad", "POST", "{{b}}/login")
        .http("login-ok", "POST", "{{b}}/login")
        .http("mounted", "GET", "{{b}}/items")
        .http("probe", "HEAD", "{{b}}/health");

    let found = f.compare_http(&[
        ("GET", "/users/{id}"),
        ("POST", "/login"),
        ("GET", "/api/v1/items"),
        ("GET", "/api/v2/items"),
        ("GET", "/health"),
    ]);

    let ambiguous = &[
        "example ? GET /users/{id}",
        "login-bad+login-ok ? POST /login",
        "mounted ? GET /api/v1/items+GET /api/v2/items",
        "probe ? GET /health",
    ];
    assert_eq!(found, expected([&[], &[], &[], ambiguous, &[]]));
}

#[test]
fn a_longer_path_is_no_match_when_the_same_base_already_has_it() {
    let f = Fixture::new()
        .http("admin", "GET", "{{b}}/admin/users")
        .http("users", "GET", "{{b}}/users");

    let found = f.compare_http(&[("GET", "/admin/users")]);
    assert_eq!(found[0], ["admin = GET /admin/users"]);
    assert_eq!(found[2], ["users"]);
}

#[test]
fn only_scanned_and_readable_requests_can_be_not_found() {
    let f = Fixture::new()
        .http("broken", "GET", "'")
        .http("empty", "GET", "")
        .http("whole", "GET", "{{users_url}}")
        .save("socket", "kind: ws\nmethod: GET\nurl: 'wss://h/live'\n");

    let found = f.compare_http(&[("GET", "/users")]);

    let not_checked = &["broken", "empty", "socket", "whole"].map(|n| format!("{n}.http.yaml"));
    assert!(found[2].is_empty());
    assert_eq!(found[4], not_checked);
}

#[test]
fn warns_when_a_scanned_kind_has_no_endpoint() {
    let f = Fixture::new().http("old", "GET", "{{b}}/orders");

    let report = f.try_compare(json!(["http", "ws"]), json!([])).unwrap();
    assert_eq!(report["not_found"][0]["name"], "old");
    assert_eq!(report["warnings"].as_array().unwrap().len(), 2);
}

#[test]
fn compares_websocket_paths() {
    let f = Fixture::new()
        .save(
            "live",
            "kind: ws\nmethod: GET\nurl: '{{ws}}/live/{{room}}'\n",
        )
        .save("gone", "kind: ws\nmethod: GET\nurl: 'wss://h/old'\n");

    let found = f.compare(
        json!(["ws"]),
        json!([{"kind": "ws", "path": "/live/:room"}]),
    );

    assert_eq!(
        found,
        expected([&["live = /live/:room"], &[], &["gone"], &[], &[]])
    );
}

fn graphql(query: &str) -> String {
    format!(
        "kind: graphql\nmethod: POST\nurl: '{{{{b}}}}/graphql'\nbody:\n  type: graphql\n  query: '{query}'\n"
    )
}

#[test]
fn compares_graphql_root_fields() {
    let f = Fixture::new()
        .save("user", &graphql("query GetUser { user { id } }"))
        .save("both", &graphql("{ orders stats }"))
        .save("named", &graphql("query Report { summary }"))
        .save("gone", &graphql("mutation { user }"))
        .save("hidden", &graphql("mutation { login { token } }"));
    let field = |field: &str| json!({"kind": "graphql", "operation": "query", "field": field});

    let found = f.compare(
        json!(["graphql"]),
        json!([
            field("user"),
            field("orders"),
            field("report"),
            field("next")
        ]),
    );

    assert_eq!(
        found,
        expected([
            &["user = query user"],
            &["query next"],
            &["gone"],
            &["both ? query orders", "named ? query report"],
            &["hidden.http.yaml"],
        ])
    );
}

#[test]
fn compares_soap_actions_and_operations() {
    let soap = |action: &str, operation: &str| {
        format!(
            "kind: soap\nmethod: POST\nurl: '{{{{b}}}}/ws'\nsoap:\n  action: '{action}'\n  wsdl:\n    url: ''\n    operation: '{operation}'\n"
        )
    };
    let f = Fixture::new()
        .save("add", &soap("http://t.test/Add", ""))
        .save("div", &soap("", "Div"))
        .save("mul", &soap("http://old.test/Mul", "Mul"))
        .save("sub", &soap("http://t.test/Sub", "Sub"))
        .save("unnamed", &soap("", ""))
        .save("variable", &soap("{{action}}", ""));

    let found = f.compare(
        json!(["soap"]),
        json!([
            {"kind": "soap", "action": "\"http://t.test/Add\"", "operation": "Add"},
            {"kind": "soap", "operation": "Div"},
            {"kind": "soap", "action": "http://t.test/Mul"},
        ]),
    );

    assert_eq!(
        found,
        expected([
            &["add = Add \"http://t.test/Add\"", "div = Div"],
            &[],
            &["sub"],
            &["mul ? http://t.test/Mul"],
            &["unnamed.http.yaml", "variable.http.yaml"],
        ])
    );
}

#[test]
fn compares_grpc_services_and_methods() {
    let grpc = |service: &str, method: &str| {
        format!(
            "kind: grpc\nmethod: POST\nurl: '{{{{b}}}}'\ngrpc:\n  source: reflection\n  service: {service}\n  method: {method}\n"
        )
    };
    let f = Fixture::new()
        .save("hello", &grpc("greeter.v1.Greeter", "SayHello"))
        .save("bye", &grpc("greeter.v1.Greeter", "SayBye"))
        .save("old", &grpc("greeter.v0.Greeter", "SayHello"));

    let found = f.compare(
        json!(["grpc"]),
        json!([
            {"kind": "grpc", "service": ".greeter.v1.Greeter", "method": "SayHello"},
            {"kind": "grpc", "service": "Greeter", "method": "SayBye"},
        ]),
    );

    assert_eq!(
        found,
        expected([
            &["hello = .greeter.v1.Greeter/SayHello"],
            &[],
            &["old"],
            &["bye ? Greeter/SayBye"],
            &[],
        ])
    );
}

#[test]
fn a_hidden_part_is_never_shown_nor_confirmed() {
    const KEY: &str = "sk_live_zzs1234567890";
    let f = Fixture::new()
        .http(
            "hook",
            "GET",
            &format!("https://u:zzspass@h/hook/{KEY}?token=zzstoken"),
        )
        .http("other", "GET", &format!("https://h/other/{KEY}"));

    let compare = |path: String| {
        let endpoints = json!([{ "kind": "http", "method": "GET", "path": path }]);
        f.try_compare(json!(["http"]), endpoints).unwrap()
    };
    let right = compare(format!("/hook/{KEY}"));
    let wrong = compare("/hook/another".into());
    let route = compare("/hook/{key}".into());

    for key in ["matched", "not_found", "not_checked"] {
        assert_eq!(right[key], wrong[key], "{key}");
    }
    assert_eq!(
        right["ambiguous"][0]["reason"],
        wrong["ambiguous"][0]["reason"]
    );
    assert_eq!(
        right["ambiguous"][0]["requests"],
        wrong["ambiguous"][0]["requests"]
    );
    assert_eq!(short(&route)[0], ["hook = GET /hook/{key}"]);
    assert_eq!(short(&route)[4], ["other.http.yaml"]);
    assert!(!route.to_string().contains("zzs"), "{route}");
}

#[test]
fn refuses_an_endpoint_it_cannot_compare() {
    let f = Fixture::new();
    for (kinds, endpoint, expected) in [
        (
            json!(["ws"]),
            json!({"kind": "http", "path": "/a"}),
            "`kinds`",
        ),
        (
            json!(["http"]),
            json!({"kind": "http", "path": "https://h/a"}),
            "`path`",
        ),
        (
            json!(["http"]),
            json!({"kind": "http", "path": "{{b}}/a"}),
            "`path`",
        ),
        (
            json!(["soap"]),
            json!({"kind": "soap", "action": " "}),
            "`action`",
        ),
        (
            json!(["grpc"]),
            json!({"kind": "grpc", "service": "", "method": "M"}),
            "`service`",
        ),
        (
            json!(["graphql"]),
            json!({"kind": "graphql", "operation": "query", "field": ""}),
            "`field`",
        ),
    ] {
        let error = f.try_compare(kinds, json!([endpoint])).unwrap_err();
        assert!(error.message.starts_with("endpoints[0]"), "{error}");
        assert!(error.message.contains(expected), "{error}");
    }
    let many = vec![json!({"kind": "ws", "path": "/a"}); MAX_ENDPOINTS + 1];
    assert!(f.try_compare(json!(["ws"]), json!(many)).is_err());
}
