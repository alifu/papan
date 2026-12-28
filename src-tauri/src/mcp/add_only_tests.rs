//! Add-only collections: the tools may add to them and change nothing that exists.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use super::*;
use crate::error::{AppError, ErrorCode};
use crate::journey::model::{Journey, JourneyNode, NodeType};
use crate::mcp::removal::mark_for_removal;
use crate::mcp::rescan::compare_endpoints;
use crate::mcp::write_env::{create_environment, set_variables, update_environment};
use crate::mcp::write_protos::write_protos;
use crate::store::types::ScriptTarget;

const PROTO: &str = "syntax = \"proto3\";\npackage g;\nmessage Req { string a = 1; }\n\
                     service S { rpc Call(Req) returns (Req); }\n";

/// A collection with one of everything, then switched to add-only.
fn existing() -> Fixture {
    let f = fixture();
    create_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Users",
            "scripts": {"pre_request": "pm.test('old')"}})),
    )
    .unwrap();
    create_request(
        &f.app(),
        args(
            json!({"collection_id": f.id, "name": "List", "kind": "http",
            "content": {"url": "{{base_url}}/users"}}),
        ),
    )
    .unwrap();
    create_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Dev",
            "variables": [{"name": "in_env", "value": "1"}]})),
    )
    .unwrap();
    set_variables(
        &f.app(),
        args(
            json!({"collection_id": f.id, "variables": [{"name": "base_url", "value": "a.test"}]}),
        ),
    )
    .unwrap();
    switch(&f, true);
    f
}

fn switch(f: &Fixture, on: bool) {
    Store::new(&f.app())
        .unwrap()
        .set_add_only(&f.id, on)
        .unwrap();
}

/// Every file of the collection, by path.
fn files(f: &Fixture) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
            } else {
                found.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(&f.dir.path().join("demo"), &mut found);
    found
}

#[track_caller]
fn refused(result: Result<Value, AppError>) {
    let error = result.unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput, "{error}");
    assert!(error.message.contains("add-only"), "{error}");
    assert!(error.message.contains("in Papan"), "{error}");
}

fn request_revision(f: &Fixture) -> Value {
    read::get_request(&f.app(), &f.id, "list.http.yaml").unwrap()["revision"].clone()
}

fn set(f: &Fixture, env: Option<&str>, name: &str) -> Result<Value, AppError> {
    set_variables(
        &f.app(),
        args(
            json!({"collection_id": f.id, "env": env, "variables": [{"name": name, "value": "x"}]}),
        ),
    )
}

fn protos(f: &Fixture, path: &str, text: &str, replace: bool) -> Result<Value, AppError> {
    write_protos(
        &f.app(),
        args(json!({"collection_id": f.id, "replace": replace,
            "files": [{"path": path, "text": text}]})),
    )
}

#[test]
fn off_by_default_and_listed_when_on() {
    let f = fixture();
    let listed = || read::list_collections(&f.app()).unwrap()[0]["collection"]["add_only"].clone();

    assert_eq!(listed(), false);
    switch(&f, true);
    assert_eq!(listed(), true);
    switch(&f, false);
    assert_eq!(listed(), false);
}

#[test]
fn refuses_every_change_of_what_exists() {
    let f = existing();
    let before = files(&f);
    let scripts = write_scripts::get_scripts(
        &f.app(),
        args(json!({"collection_id": f.id, "folder": "users"})),
    )
    .unwrap();

    refused(update_collection(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Other"})),
    ));
    refused(update_collection(
        &f.app(),
        args(json!({"collection_id": f.id, "revision": "x",
            "scripts": {"pre_request": "1"}})),
    ));
    refused(update_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "path": "users", "name": "Other"})),
    ));
    refused(update_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "path": "users",
            "revision": scripts["revision"], "scripts": {"pre_request": "1"}})),
    ));
    refused(update_request(
        &f.app(),
        args(json!({"collection_id": f.id, "path": "list.http.yaml",
            "revision": request_revision(&f), "content": {"url": "{{base_url}}/x"}})),
    ));
    refused(update_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "env": "dev", "name": "Other"})),
    ));
    refused(mark_for_removal(
        &f.app(),
        args(json!({"collection_id": f.id,
            "items": [{"type": "request", "path": "list.http.yaml"}]})),
    ));

    assert_eq!(files(&f), before);
    let store = Store::new(&f.app()).unwrap();
    assert!(store.pending_removals().unwrap().is_empty());
}

#[test]
fn refuses_a_variable_that_exists_or_shadows_one() {
    let f = existing();
    let before = files(&f);

    refused(set(&f, None, "base_url"));
    refused(set(&f, Some("dev"), "in_env"));
    // The environment would override the collection, and the other way round.
    refused(set(&f, Some("dev"), "base_url"));
    refused(set(&f, None, "in_env"));
    assert_eq!(files(&f), before);

    set(&f, None, "added").unwrap();
    set(&f, Some("dev"), "added_to_dev").unwrap();
}

#[test]
fn still_creates_new_things() {
    let f = existing();
    let before = files(&f);

    create_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Orders",
            "scripts": {"pre_request": "pm.test('new')"}})),
    )
    .unwrap();
    create_request(
        &f.app(),
        args(
            json!({"collection_id": f.id, "parent": "users", "name": "Add", "kind": "http",
            "content": {"url": "{{base_url}}/users"}}),
        ),
    )
    .unwrap();
    create_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Staging",
            "variables": [{"name": "base_url", "value": "b.test"}]})),
    )
    .unwrap();
    protos(&f, "new.proto", PROTO, false).unwrap();

    let after = files(&f);
    for (path, bytes) in before {
        assert_eq!(after[&path], bytes, "{}", path.display());
    }
}

#[test]
fn a_new_script_cannot_stop_an_existing_one_from_running() {
    let f = fixture();
    // The user's own script: it was never listed as unapproved.
    let mut store = Store::new(&f.app()).unwrap();
    let target = ScriptTarget::Collection {
        collection_id: f.id.clone(),
    };
    let mine = crate::store::types::Scripts {
        pre_request: "pm.variables.set('a', 1)".into(),
        post_response: String::new(),
        ..Default::default()
    };
    store.write_scripts_if(&target, &mine, None).unwrap();
    switch(&f, true);

    refused(create_request(
        &f.app(),
        args(
            json!({"collection_id": f.id, "name": "Copy", "kind": "http",
            "content": {"scripts": {"pre_request": "pm.variables.set('a',  1)"}}}),
        ),
    ));
    refused(create_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Copy",
            "scripts": {"post_response": mine.pre_request}})),
    ));

    assert!(!store.approvals().load().blocks(&mine.pre_request));
}

#[test]
fn a_new_script_cannot_stop_an_existing_journey_script() {
    let f = fixture();
    let journey = Journey {
        name: "Signup".into(),
        nodes: vec![JourneyNode {
            script: "pm.variables.set('a', 1)".into(),
            ..JourneyNode::new("s", NodeType::Script)
        }],
        ..Journey::default()
    };
    crate::journey::disk::write(&f.dir.path().join("demo"), None, &journey).unwrap();
    let copy = |name: &str| {
        create_request(
            &f.app(),
            args(json!({"collection_id": f.id, "name": name, "kind": "http",
                "content": {"scripts": {"pre_request": "pm.variables.set('a',  1)"}}})),
        )
    };
    switch(&f, true);

    refused(copy("Copy"));

    switch(&f, false);
    copy("Copy").unwrap();
}

#[test]
fn refuses_protos_that_change_what_exists() {
    let f = fixture();
    protos(&f, "g.proto", PROTO, false).unwrap();
    create_request(
        &f.app(),
        args(
            json!({"collection_id": f.id, "name": "Call", "kind": "grpc",
            "content": {"url": "http://a.test:50051", "grpc": {
                "source": "protos", "protos": ["g.proto"], "import_paths": [],
                "service": "g.S", "method": "Call", "message": "{}"}}}),
        ),
    )
    .unwrap();
    switch(&f, true);
    let before = files(&f);
    let changed = PROTO.replace("a = 1", "a = 2");

    refused(protos(&f, "g.proto", &changed, true));
    refused(protos(&f, "g.proto", &changed, false));
    assert_eq!(files(&f), before);
    // The same content again changes nothing.
    protos(&f, "g.proto", PROTO, true).unwrap();
}

#[test]
fn a_new_environment_cannot_take_over_a_stale_selection() {
    let f = existing();
    let mut state = crate::vars::local::load(&f.app(), &f.id).unwrap();
    state.selected_env = Some("gone".into());
    crate::vars::local::save(&f.app(), &f.id, &state).unwrap();

    refused(create_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Gone"})),
    ));
}

#[test]
fn a_new_environment_is_checked_by_the_file_name_it_gets() {
    let f = existing();
    switch(&f, false);
    // Its file stays `dev`, so a new "Dev" becomes `dev-2`.
    update_environment(
        &f.app(),
        args(json!({"collection_id": f.id, "env": "dev", "name": "Other"})),
    )
    .unwrap();
    switch(&f, true);
    let select = |env: &str| {
        let mut state = crate::vars::local::load(&f.app(), &f.id).unwrap();
        state.selected_env = Some(env.into());
        crate::vars::local::save(&f.app(), &f.id, &state).unwrap();
    };
    let create = || {
        create_environment(
            &f.app(),
            args(json!({"collection_id": f.id, "name": "Dev"})),
        )
    };

    select("dev-2");
    refused(create());
    // The selected environment exists, so the new one does not replace it.
    select("dev");
    assert_eq!(create().unwrap()["env"], "dev-2");
}

#[test]
fn an_unreadable_flag_means_add_only() {
    let f = fixture();
    fs::write(f.app().join("add-only.json"), "not json").unwrap();

    assert_eq!(
        read::list_collections(&f.app()).unwrap()[0]["collection"]["add_only"],
        true
    );
    refused(update_collection(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Other"})),
    ));
    let store = Store::new(&f.app()).unwrap();
    assert!(store.set_add_only(&f.id, false).is_err());
}

#[test]
fn compare_endpoints_says_that_the_collection_is_add_only() {
    let f = existing();

    let report = compare_endpoints(
        &f.app(),
        args(json!({"collection_id": f.id, "kinds": ["http"], "endpoints": []})),
    )
    .unwrap();

    assert_eq!(report["add_only"], true);
    assert!(
        report["note"].as_str().unwrap().contains("add-only"),
        "{report}"
    );
}

#[test]
fn switching_off_allows_changes_again() {
    let f = existing();
    switch(&f, false);

    update_request(
        &f.app(),
        args(json!({"collection_id": f.id, "path": "list.http.yaml",
            "revision": request_revision(&f), "name": "Listing"})),
    )
    .unwrap();
}
