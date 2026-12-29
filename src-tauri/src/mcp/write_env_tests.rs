//! The environment and variable tools, checked on the files they leave behind.

use std::fs;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use crate::error::AppError;
use crate::mcp::read;
use crate::mcp::write_env::*;
use crate::store::Store;

const DEV: &str = "name: Dev\nnote: kept\nvariables:\n  \
    base: {value: 'https://h', note: mine}\n  \
    api_key: {value: zzs-literal}\n  \
    pw: {secret: true}\n  \
    other: {value: x}\n";

fn with_dev() -> Fixture {
    let f = fixture();
    fs::create_dir_all(f.dir.path().join("demo/environments")).unwrap();
    fs::write(dev_file(&f), DEV).unwrap();
    f
}

fn dev_file(f: &Fixture) -> std::path::PathBuf {
    f.dir.path().join("demo/environments/dev.env.yaml")
}

fn set(f: &Fixture, env: Option<&str>, variables: Value) -> Result<Value, AppError> {
    set_variables(
        &f.app(),
        args(json!({"collection_id": f.id, "env": env, "variables": variables})),
    )
}

fn create(f: &Fixture, name: &str, variables: Value) -> Result<Value, AppError> {
    create_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "name": name, "variables": variables})),
    )
}

fn names(f: &Fixture) -> Value {
    read::list_environments(&f.app(), &f.id).unwrap()["environments"].clone()
}

#[test]
fn upsert_keeps_the_other_variables_and_unknown_keys() {
    let f = with_dev();

    set(
        &f,
        Some("dev"),
        json!([{"name": "base", "value": "https://g"}, {"name": "added", "value": "1"}]),
    )
    .unwrap();

    let file = Store::open_existing(&f.app())
        .unwrap()
        .read_environment(&f.id, "dev")
        .unwrap();
    assert_eq!(file.variables["base"].value, "https://g");
    assert_eq!(file.variables["base"].extra["note"], "mine");
    assert_eq!(file.variables["added"].value, "1");
    assert_eq!(file.variables["other"].value, "x");
    assert_eq!(file.variables["api_key"].value, "zzs-literal");
    assert!(fs::read_to_string(dev_file(&f))
        .unwrap()
        .contains("note: kept"));
}

#[test]
fn collection_variables_are_set_without_an_env() {
    let f = fixture();

    let done = set(
        &f,
        None,
        json!([{"name": "base", "value": "u", "enabled": false}]),
    )
    .unwrap();

    let listed = read::list_environments(&f.app(), &f.id).unwrap();
    assert_eq!(done["collection_id"], f.id);
    assert_eq!(listed["collection_variables"]["base"]["value"], "u");
    assert_eq!(listed["collection_variables"]["base"]["enabled"], false);
}

#[test]
fn a_secret_has_no_value_and_only_enabled_can_change() {
    let f = with_dev();
    for variable in [
        json!({"name": "pw", "value": "zzs-new"}),
        json!({"name": "pw", "value": "<hidden>"}),
        json!({"name": "pw", "secret": false}),
        json!({"name": "fresh", "value": "zzs-new", "secret": true}),
        json!({"name": "other", "secret": true}),
        json!({"name": "api_key", "secret": true}),
    ] {
        let error = set(&f, Some("dev"), json!([variable])).unwrap_err();

        assert!(!error.to_string().contains("zzs"), "{variable}");
    }
    assert_eq!(fs::read_to_string(dev_file(&f)).unwrap(), DEV);

    let done = set(
        &f,
        Some("dev"),
        json!([{"name": "pw", "secret": true, "enabled": false}, {"name": "t", "secret": true}]),
    )
    .unwrap();

    let read = read::get_environment(&f.app(), &f.id, "dev").unwrap();
    assert_eq!(
        read["variables"]["pw"],
        json!({"enabled": false, "secret": true})
    );
    assert_eq!(
        read["variables"]["t"],
        json!({"enabled": true, "secret": true})
    );
    assert!(done["warnings"].to_string().contains("`t`"), "{done}");
}

#[test]
fn hidden_keeps_the_value_and_it_cannot_be_replaced() {
    let f = with_dev();

    for value in ["<hidden>", ""] {
        set(
            &f,
            Some("dev"),
            json!([{"name": "api_key", "value": value}]),
        )
        .unwrap();
    }
    for value in ["{{v}}", "zzs-other"] {
        let change = json!([{"name": "api_key", "value": value}]);
        assert!(set(&f, Some("dev"), change).is_err(), "{value}");
    }

    let text = fs::read_to_string(dev_file(&f)).unwrap();
    assert!(text.contains("zzs-literal"));
}

#[test]
fn new_literals_markers_and_repeats_are_refused() {
    let f = with_dev();
    for variables in [
        json!([{"name": "session_token", "value": "zzs-new"}]),
        json!([{"name": "n", "value": "Bearer zzsabcdefgh"}]),
        json!([{"name": "n", "value": "<hidden>"}]),
        json!([{"name": "<hidden>", "value": "1"}]),
        json!([{"name": "other", "value": "1"}, {"name": "other", "value": "2"}]),
        json!([{"name": "other", "value": "1"}, {"name": "{bad}", "value": "2"}]),
    ] {
        assert!(
            set(&f, Some("dev"), variables.clone()).is_err(),
            "{variables}"
        );
    }
    assert_eq!(fs::read_to_string(dev_file(&f)).unwrap(), DEV);
    set(
        &f,
        Some("dev"),
        json!([{"name": "auth_header", "value": "Bearer {{t}}"}]),
    )
    .unwrap();
}

#[test]
fn a_collection_can_have_500_variables() {
    let f = fixture();
    let many: Vec<Value> = (0..500).map(|n| json!({"name": format!("v{n}")})).collect();
    set(&f, None, json!(many)).unwrap();

    assert!(set(&f, None, json!([{"name": "one_more"}])).is_err());
    set(&f, None, json!([{"name": "v0", "value": "still editable"}])).unwrap();
}

#[test]
fn creates_and_renames_an_environment() {
    let f = fixture();

    let made = create(&f, "Staging", json!([{"name": "base", "value": "u"}])).unwrap();
    let renamed = update_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "env": made["env"], "name": "Live"})),
    )
    .unwrap();

    assert_eq!(made["env"], "staging");
    assert_eq!(renamed["env"], "staging");
    assert_eq!(names(&f)[0]["name"], "Live");
    let read = read::get_environment(&f.app(), &f.id, "staging").unwrap();
    assert_eq!(read["variables"]["base"]["value"], "u");
}

#[test]
fn a_refused_or_repeated_environment_leaves_nothing_new() {
    let f = fixture();
    create(&f, "Dev", json!([])).unwrap();

    let repeated = create(&f, "DEV", json!([])).unwrap_err();
    let literal = create(&f, "Other", json!([{"name": "password", "value": "zzs"}]));

    assert!(repeated.message.contains("`dev`"), "{repeated}");
    assert!(literal.is_err());
    assert_eq!(names(&f).as_array().unwrap().len(), 1);
}

#[test]
fn a_collection_can_have_50_environments() {
    let f = fixture();
    for n in 0..50 {
        create(&f, &format!("E{n}"), json!(null)).unwrap();
    }

    assert!(create(&f, "One more", json!(null)).is_err());
    assert_eq!(names(&f).as_array().unwrap().len(), 50);
}
