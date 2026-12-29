//! Scripts written through the tools do not run until the user approves them in the app.

use std::fs;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use super::*;
use crate::engine::http::script_chains::{collect_chains, Chains};
use crate::store::types::RequestContent;

fn location(f: &Fixture, path: &str) -> RequestLocation {
    RequestLocation::Collection {
        collection_id: f.id.clone(),
        path: path.into(),
    }
}

/// The chains of a Send of the request at `path`, as saved.
fn chains(f: &Fixture, path: &str) -> Chains {
    let mut store = Store::open_existing(&f.app()).unwrap();
    let location = location(f, path);
    let content = store.read_request(&location).unwrap().content;
    collect_chains(&store, &location, &content.scripts).unwrap()
}

fn runs(chains: &Chains) -> Vec<&str> {
    let all = chains.pre_request.iter().chain(&chains.post_response);
    all.map(|script| script.source.as_str())
        .filter(|source| !source.trim().is_empty())
        .collect()
}

fn request(f: &Fixture, name: &str, content: Value) -> Value {
    create_request(
        &f.app(),
        args(json!({"collection_id": f.id, "name": name, "kind": "http", "content": content})),
    )
    .unwrap()
}

#[test]
fn scripts_written_through_every_tool_do_not_run() {
    let f = fixture();
    create_folder(
        &f.app(),
        args(json!({
            "collection_id": f.id, "name": "Users", "scripts": {"pre_request": "folder();"}
        })),
    )
    .unwrap();
    create_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "parent": "users", "name": "R", "kind": "http",
            "content": {"scripts": {"post_response": "request();"}}
        })),
    )
    .unwrap();
    let revision = write_scripts::get_scripts(&f.app(), args(json!({"collection_id": f.id})))
        .unwrap()["revision"]
        .clone();
    let done = update_collection(
        &f.app(),
        args(json!({
            "collection_id": f.id, "revision": revision, "scripts": {"pre_request": "all();"}
        })),
    )
    .unwrap();

    assert_eq!(runs(&chains(&f, "users/r.http.yaml")), Vec::<&str>::new());
    assert!(done["warnings"].to_string().contains("approve"), "{done}");
}

#[test]
fn a_changed_request_script_stops_running_and_the_kept_one_still_runs() {
    let f = fixture();
    request(&f, "R", json!({}));
    let mut store = Store::open_existing(&f.app()).unwrap();
    let content = RequestContent {
        scripts: Scripts {
            pre_request: "mine();".into(),
            post_response: "also_mine();".into(),
            ..Scripts::default()
        },
        ..RequestContent::new("GET", "https://a.com")
    };
    store
        .write_request(&location(&f, "r.http.yaml"), &content)
        .unwrap();
    assert_eq!(runs(&chains(&f, "r.http.yaml")).len(), 2);

    let revision = read::get_request(&f.app(), &f.id, "r.http.yaml").unwrap()["revision"].clone();
    update_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "path": "r.http.yaml", "revision": revision,
            "content": {"scripts": {"pre_request": "theirs();"}}
        })),
    )
    .unwrap();

    assert_eq!(runs(&chains(&f, "r.http.yaml")), ["also_mine();"]);
}

#[test]
fn a_script_moved_or_copied_elsewhere_still_does_not_run() {
    let f = fixture();
    request(
        &f,
        "R",
        json!({"scripts": {"pre_request": "theirs();\nmore();"}}),
    );
    let requests = f.dir.path().join("demo/requests");
    let text = fs::read_to_string(requests.join("r.http.yaml")).unwrap();
    fs::write(requests.join("copy.http.yaml"), text).unwrap();
    let mut store = Store::open_existing(&f.app()).unwrap();
    store.create_folder(&f.id, "", "Deep").unwrap();
    store.rename_node(&f.id, "r.http.yaml", "Renamed").unwrap();
    store
        .move_node(&f.id, "renamed.http.yaml", "deep", 0)
        .unwrap();

    assert!(runs(&chains(&f, "copy.http.yaml")).is_empty());
    assert!(runs(&chains(&f, "deep/renamed.http.yaml")).is_empty());
}

#[test]
fn an_unsaved_edit_of_an_unapproved_script_does_not_run() {
    let f = fixture();
    request(&f, "R", json!({"scripts": {"pre_request": "theirs();"}}));
    let store = Store::open_existing(&f.app()).unwrap();
    let draft = Scripts {
        pre_request: "theirs(); mine();".into(),
        post_response: "mine();".into(),
        ..Scripts::default()
    };

    let chains = collect_chains(&store, &location(&f, "r.http.yaml"), &draft).unwrap();

    assert_eq!(runs(&chains), ["mine();"]);
    assert_eq!(chains.notices.len(), 1);
    assert!(chains.notices[0].contains("pre-request script of the request"));
}

#[test]
fn a_scratch_copy_of_an_unapproved_script_does_not_run() {
    let f = fixture();
    request(&f, "R", json!({"scripts": {"pre_request": "theirs();"}}));
    let store = Store::open_existing(&f.app()).unwrap();
    let copied = Scripts {
        pre_request: "theirs();".into(),
        ..Scripts::default()
    };
    let id = store.create_scratch(RequestKind::Http).unwrap().id;
    let scratch = RequestLocation::Scratch { id };
    let mine = Scripts {
        pre_request: "mine();".into(),
        ..Scripts::default()
    };

    assert!(runs(&collect_chains(&store, &scratch, &copied).unwrap()).is_empty());
    assert_eq!(
        runs(&collect_chains(&store, &scratch, &mine).unwrap()),
        ["mine();"]
    );
}

#[test]
fn nothing_runs_while_the_approvals_cannot_be_read() {
    let f = fixture();
    request(&f, "R", json!({}));
    fs::write(f.app().join("unapproved-scripts.json"), "{nope").unwrap();
    let store = Store::open_existing(&f.app()).unwrap();
    let mine = Scripts {
        pre_request: "mine();".into(),
        ..Scripts::default()
    };

    let chains = collect_chains(&store, &location(&f, "r.http.yaml"), &mine).unwrap();

    assert!(runs(&chains).is_empty());
    assert!(chains.notices[0].contains("cannot read"));
}
