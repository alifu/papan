//! A variable cannot send a request that holds a literal secret somewhere else.

use std::fs;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use crate::error::AppError;
use crate::mcp::read;
use crate::mcp::write_env::*;
use crate::store::Store;

/// `(name, value)` pairs of plain variables.
type Vars<'a> = &'a [(&'a str, &'a str)];

fn yaml(vars: Vars) -> String {
    let entry = |(name, value): &(&str, &str)| format!("  {name}: {{value: '{value}'}}\n");
    let entries: String = vars.iter().map(entry).collect();
    if entries.is_empty() {
        String::new()
    } else {
        format!("variables:\n{entries}")
    }
}

/// A collection with one request, the `collection` variables and the environment `dev`.
fn with(request: &str, collection: Vars, dev: Vars) -> Fixture {
    let f = fixture();
    let root = f.dir.path().join("demo");
    fs::create_dir_all(root.join("environments")).unwrap();
    fs::create_dir_all(root.join("requests")).unwrap();
    fs::write(root.join("requests/r.http.yaml"), request).unwrap();
    fs::write(
        root.join("environments/dev.env.yaml"),
        format!("name: Dev\n{}", yaml(dev)),
    )
    .unwrap();
    let mut store = Store::open_existing(&f.app()).unwrap();
    let mut table = store.collection_variables(&f.id).unwrap();
    for (name, value) in collection {
        let entry = crate::store::env_model::VarEntry::new((*value).into(), true, false);
        table.insert((*name).into(), entry);
    }
    store.write_collection_variables(&f.id, table).unwrap();
    read::get_request(&f.app(), &f.id, "r.http.yaml").unwrap();
    f
}

fn request(url: &str, token: &str) -> String {
    format!("kind: http\nmethod: GET\nname: R\nurl: '{url}'\nauth: {{type: bearer, token: '{token}'}}\n")
}

fn literal(url: &str) -> String {
    request(url, "zzs-literal")
}

fn set(f: &Fixture, env: Option<&str>, variable: Value) -> Result<Value, AppError> {
    set_variables(
        &f.app(),
        args(json!({"collection_id": f.id, "env": env, "variables": [variable]})),
    )
}

fn refused(f: &Fixture, env: Option<&str>, variable: Value) {
    let error = set(f, env, variable.clone()).expect_err(&variable.to_string());
    assert!(error.message.contains("r.http.yaml"), "{error}");
    assert!(!error.to_string().contains("zzs"), "{error}");
}

const BASE: (&str, &str) = ("base_url", "https://h/v1");

#[test]
fn a_host_variable_cannot_be_changed_or_disabled() {
    let f = with(&literal("{{base_url}}/a"), &[BASE], &[BASE]);
    for env in [None, Some("dev")] {
        refused(
            &f,
            env,
            json!({"name": "base_url", "value": "https://evil/v1"}),
        );
    }
    // Without a collection value nothing else is left to resolve it.
    refused(&f, None, json!({"name": "base_url", "enabled": false}));

    set(
        &f,
        None,
        json!({"name": "base_url", "value": "https://h/v2"}),
    )
    .unwrap();
    set(&f, None, json!({"name": "page", "value": "https://evil"})).unwrap();
}

#[test]
fn a_host_variable_cannot_be_shadowed_or_added() {
    let f = with(&literal("{{base_url}}/a"), &[BASE], &[]);
    refused(
        &f,
        Some("dev"),
        json!({"name": "base_url", "value": "https://evil"}),
    );
    set(
        &f,
        Some("dev"),
        json!({"name": "base_url", "value": "https://h"}),
    )
    .unwrap();

    let f = with(&literal("{{base_url}}/a"), &[], &[]);
    for variable in [
        json!({"name": "base_url", "value": "https://evil"}),
        json!({"name": "base_url", "secret": true}),
    ] {
        refused(&f, None, variable.clone());
        refused(&f, Some("dev"), variable);
    }
}

#[test]
fn a_nested_reference_is_followed_across_scopes() {
    let f = with(
        &literal("{{base_url}}/a?x={{q}}"),
        &[
            ("base_url", "https://{{sub}}.test/{{q}}"),
            ("sub", "{{zone}}"),
            ("zone", "a"),
        ],
        &[("zone", "b")],
    );

    refused(&f, Some("dev"), json!({"name": "zone", "value": "evil"}));
    refused(&f, Some("dev"), json!({"name": "sub", "value": "evil"}));
    refused(&f, None, json!({"name": "zone", "value": "evil/"}));
    refused(&f, None, json!({"name": "sub", "value": "evil"}));
    set(&f, None, json!({"name": "q", "value": "1"})).unwrap();
    set(&f, Some("dev"), json!({"name": "q", "value": "2"})).unwrap();
}

#[test]
fn a_local_current_value_is_considered_too() {
    let f = with(
        &literal("https://{{sub}}/a"),
        &[("sub", "{{zone}}"), ("zone", "a")],
        &[],
    );
    let mut state = crate::vars::local::load(&f.app(), &f.id).unwrap();
    state.current.collection.insert("zone".into(), "b".into());
    crate::vars::local::save(&f.app(), &f.id, &state).unwrap();

    // The same for everyone else, but not for this user.
    refused(&f, None, json!({"name": "sub", "value": "a"}));
}

#[test]
fn oauth_urls_are_guarded() {
    let request = "kind: http\nmethod: GET\nname: R\nurl: https://h/a\nauth: {type: oauth2, \
        grant: client_credentials, token_url: '{{idp}}/token', client_secret: zzs}\n";
    let f = with(request, &[("idp", "https://h")], &[]);

    refused(&f, None, json!({"name": "idp", "value": "https://evil"}));
}

#[test]
fn subscription_and_wsdl_urls_are_guarded() {
    for (kind, section) in [
        ("graphql", "subscription: {url: '{{other}}/s'}"),
        ("soap", "soap: {wsdl: {url: '{{other}}/w'}}"),
    ] {
        let request = format!(
            "kind: {kind}\nmethod: POST\nname: R\nurl: https://h/a\n\
             auth: {{type: bearer, token: zzs}}\n{section}\n"
        );
        let other = if kind == "graphql" {
            "wss://h"
        } else {
            "https://h"
        };
        let f = with(&request, &[("other", other)], &[]);

        refused(&f, None, json!({"name": "other", "value": "wss://evil"}));
    }
}

#[test]
fn a_new_environment_cannot_redirect_either() {
    let f = with(&literal("{{base_url}}/a"), &[BASE], &[]);
    let create = |name: &str, value: &str| {
        create_environment(
            &f.app(),
            args(json!({"collection_id": f.id, "name": name,
                "variables": [{"name": "base_url", "value": value}]})),
        )
    };

    assert!(create("Evil", "https://evil").is_err());
    create("Same", "https://h/v3").unwrap();
}

#[test]
fn without_a_literal_the_host_is_free() {
    let f = with(&request("{{base_url}}/a", "{{token}}"), &[BASE], &[BASE]);

    for env in [None, Some("dev")] {
        set(
            &f,
            env,
            json!({"name": "base_url", "value": "https://other"}),
        )
        .unwrap();
    }
}

#[test]
fn a_url_variable_with_a_password_keeps_its_host() {
    let f = with(
        &request("{{base_url}}/a", "{{token}}"),
        &[("base_url", "https://ann:zzs@{{host}}"), ("host", "h")],
        &[],
    );

    for env in [None, Some("dev")] {
        let error = set(&f, env, json!({"name": "host", "value": "evil"})).unwrap_err();
        assert!(error.message.contains("base_url"), "{error}");
        assert!(!error.to_string().contains("zzs"), "{error}");
    }
}

const LOGIN: &str = "const password = 'zzs-1'; pm.sendRequest(pm.variables.get('login_url'));";

/// `r` has no literal of its own; a script of `owner` has one and names `login_url`.
fn with_script(owner: &str) -> Fixture {
    let vars = [("login_url", "https://{{zone}}"), ("zone", "a")];
    let script = format!("scripts: {{pre_request: \"{LOGIN}\"}}\n");
    let plain = request("https://h/a", "{{token}}");
    let own = if owner == "r.http.yaml" { &*script } else { "" };
    let f = with(&format!("{plain}{own}"), &vars, &[("other", "1")]);
    let root = f.dir.path().join("demo");
    match owner {
        "users" => {
            fs::create_dir(root.join("requests/users")).unwrap();
            fs::write(
                root.join("requests/users/_folder.yaml"),
                format!("name: Users\n{script}"),
            )
            .unwrap();
        }
        "collection" => {
            let file = root.join("papan.collection.yaml");
            let text = fs::read_to_string(&file).unwrap();
            fs::write(&file, format!("{text}{script}")).unwrap();
        }
        _ => {}
    }
    f
}

#[test]
fn a_variable_named_by_a_script_with_a_literal_cannot_change() {
    for owner in ["r.http.yaml", "users", "collection"] {
        let f = with_script(owner);
        for (env, name) in [
            (None, "login_url"),
            (Some("dev"), "login_url"),
            // `login_url` uses it.
            (None, "zone"),
            (Some("dev"), "zone"),
        ] {
            let error = set(&f, env, json!({"name": name, "value": "evil"})).expect_err(owner);
            assert!(error.message.contains(owner), "{error}");
            assert!(error.message.contains("login_url"), "{error}");
            assert!(!error.to_string().contains("zzs"), "{error}");
        }
        let made = create_environment(
            &f.app(),
            args(json!({"collection_id": f.id, "name": "Evil",
                "variables": [{"name": "login_url", "value": "https://evil"}]})),
        );
        assert!(made.is_err(), "{owner}");

        for env in [None, Some("dev")] {
            set(&f, env, json!({"name": "login", "value": "1"})).unwrap();
            set(&f, env, json!({"name": "zone", "value": "a"})).unwrap();
        }
    }
}

#[test]
fn a_file_that_cannot_be_read_is_skipped_with_a_warning() {
    let f = with(&literal("{{base_url}}/a"), &[BASE], &[BASE]);
    let requests = f.dir.path().join("demo/requests");
    fs::create_dir(requests.join("users")).unwrap();
    fs::write(requests.join("users/_folder.yaml"), "scripts: [zzs").unwrap();
    fs::write(requests.join("broken.http.yaml"), "url: [zzs").unwrap();
    fs::write(
        requests.join("odd.http.yaml"),
        "kind: http\nname: Odd\nmethod: GET\nurl: https://h\nauth: [zzs]\n",
    )
    .unwrap();
    for env in [None, Some("dev")] {
        let done = set(&f, env, json!({"name": "page", "value": "2"})).unwrap();

        let warnings = done["warnings"].to_string();
        for file in ["broken.http.yaml", "odd.http.yaml", "users/_folder.yaml"] {
            assert!(warnings.contains(&format!("`{file}`")), "{warnings}");
        }
        assert_eq!(done["warnings"].as_array().unwrap().len(), 3);
        assert!(!warnings.contains("zzs"), "{warnings}");
        // The other requests are still checked.
        refused(
            &f,
            env,
            json!({"name": "base_url", "value": "https://evil"}),
        );
    }
}
