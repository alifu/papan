//! The create and update tools, checked on the files they leave behind.

use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use tempfile::TempDir;

use super::*;
use crate::error::{AppError, ErrorCode};

pub(in crate::mcp) struct Fixture {
    pub(in crate::mcp) dir: TempDir,
    pub(in crate::mcp) id: String,
}

impl Fixture {
    pub(in crate::mcp) fn app(&self) -> PathBuf {
        self.dir.path().join("app")
    }

    fn file(&self, rel: &str) -> PathBuf {
        self.dir.path().join("demo/requests").join(rel)
    }

    fn tree(&self) -> Value {
        read::list_collections(&self.app()).unwrap()
    }
}

pub(in crate::mcp) fn args<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

pub(in crate::mcp) fn fixture() -> Fixture {
    let dir = TempDir::new().unwrap();
    Store::new(&dir.path().join("app")).unwrap();
    let made = create_collection(
        &dir.path().join("app"),
        args(json!({"name": "Demo", "parent_folder": dir.path()})),
    )
    .unwrap();
    let id = made["collection_id"].as_str().unwrap().to_string();
    Fixture { dir, id }
}

fn folder(f: &Fixture, parent: &str, name: &str) -> Result<Value, AppError> {
    create_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "parent": parent, "name": name})),
    )
}

fn request(f: &Fixture, name: &str, content: Value) -> Result<Value, AppError> {
    create_request(
        &f.app(),
        args(json!({"collection_id": f.id, "name": name, "kind": "http", "content": content})),
    )
}

fn change(f: &Fixture, path: &str, revision: &Value, content: Value) -> Result<Value, AppError> {
    update_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "path": path, "revision": revision, "content": content
        })),
    )
}

fn new_collection(f: &Fixture, parent: &Path, name: &str) -> Result<Value, AppError> {
    create_collection(
        &f.app(),
        args(json!({"name": name, "parent_folder": parent})),
    )
}

#[test]
fn creates_and_registers_a_collection() {
    let f = fixture();

    assert_eq!(f.tree()[0]["collection"]["name"], "Demo");
    assert_eq!(f.tree()[0]["collection"]["scripts_trusted"], true);
    assert!(f.dir.path().join("demo/papan.collection.yaml").is_file());
}

#[test]
fn parent_folder_must_be_an_existing_folder_outside_papan() {
    let f = fixture();
    fs::write(f.dir.path().join("file"), "x").unwrap();
    for parent in [
        PathBuf::from("relative/dir"),
        f.dir.path().join("missing"),
        f.dir.path().join("file"),
        f.app(),
        f.dir.path().join("demo"),
        f.dir.path().join("demo/requests"),
    ] {
        let error = new_collection(&f, &parent, "Other").unwrap_err();

        assert_ne!(error.code, ErrorCode::Internal, "{parent:?}");
        assert!(!parent.join("other").exists(), "{parent:?}");
    }
    assert_eq!(f.tree().as_array().unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn a_link_into_app_data_or_a_collection_is_refused() {
    let f = fixture();
    for (link, target) in [("to-app", f.app()), ("to-demo", f.dir.path().join("demo"))] {
        let link = f.dir.path().join(link);
        std::os::unix::fs::symlink(&target, &link).unwrap();

        assert!(new_collection(&f, &link, "Other").is_err());
        assert!(!target.join("other").exists());
    }
}

#[test]
fn a_repeated_collection_name_returns_the_existing_one() {
    let f = fixture();

    let error = new_collection(&f, f.dir.path(), "DEMO").unwrap_err();

    assert!(error.message.contains(&f.id), "{error}");
    assert_eq!(f.tree().as_array().unwrap().len(), 1);
}

#[test]
fn a_malformed_registry_leaves_no_new_folder() {
    let f = fixture();
    fs::write(f.app().join("collections.json"), "not json").unwrap();

    assert!(new_collection(&f, f.dir.path(), "Other").is_err());

    assert!(!f.dir.path().join("other").exists());
    assert_eq!(
        fs::read_to_string(f.app().join("collections.json")).unwrap(),
        "not json"
    );
}

#[test]
fn renaming_a_collection_keeps_its_folder() {
    let f = fixture();

    update_collection(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Shop"})),
    )
    .unwrap();

    assert_eq!(f.tree()[0]["collection"]["name"], "Shop");
    assert!(f.dir.path().join("demo/papan.collection.yaml").is_file());
}

#[test]
fn creates_and_renames_a_folder_without_moving_it() {
    let f = fixture();
    let made = folder(&f, "", "Users").unwrap();
    let inner = folder(&f, "users", "Admins").unwrap();

    let renamed = update_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "path": made["path"], "name": "People"})),
    )
    .unwrap();

    assert_eq!(made["path"], "users");
    assert_eq!(inner["path"], "users/admins");
    assert_eq!(renamed["path"], "users");
    assert_eq!(f.tree()[0]["children"][0]["name"], "People");
    assert_eq!(f.tree()[0]["children"][0]["children"][0]["name"], "Admins");
}

#[test]
fn a_name_used_in_the_same_parent_is_refused_with_its_path() {
    let f = fixture();
    folder(&f, "", "Users").unwrap();
    request(&f, "Ping", json!({})).unwrap();

    let folder_error = folder(&f, "", "users").unwrap_err();
    let request_error = request(&f, "PING", json!({})).unwrap_err();

    assert!(folder_error.message.contains("`users`"), "{folder_error}");
    assert!(
        request_error.message.contains("`ping.http.yaml`"),
        "{request_error}"
    );
    assert_eq!(f.tree()[0]["children"].as_array().unwrap().len(), 2);
    folder(&f, "users", "Users").unwrap();
}

#[test]
fn a_new_request_is_the_starter_with_what_was_sent() {
    let f = fixture();

    let made = request(
        &f,
        "Login",
        json!({"method": "POST", "url": "{{base}}/login",
               "body": {"type": "json", "text": "{\"password\": \"{{pw}}\"}"}}),
    )
    .unwrap();

    let read = read::get_request(&f.app(), &f.id, "login.http.yaml").unwrap();
    assert_eq!(made["path"], "login.http.yaml");
    assert_eq!(made["revision"], read["revision"]);
    assert_eq!(read["content"]["method"], "POST");
    assert_eq!(read["content"]["auth"]["type"], "none");
}

#[test]
fn a_refused_request_leaves_nothing() {
    let f = fixture();
    for content in [
        json!({"auth": {"type": "bearer", "token": "zzs-literal"}}),
        json!({"headers": [{"name": "X-Api-Key", "value": "<hidden>"}]}),
        json!({"soap": {"action": "a"}}),
        json!({"kind": "grpc"}),
        json!({"method": "not a method"}),
    ] {
        assert!(request(&f, "Login", content.clone()).is_err(), "{content}");
    }

    assert_eq!(f.tree()[0]["children"], json!([]));
}

#[test]
fn updates_a_request_and_keeps_its_path_and_literal_secret() {
    let f = fixture();
    fs::write(
        f.file("r.http.yaml"),
        "kind: http\nmethod: GET\nname: R\nurl: https://h/a\nauth: {type: bearer, token: zzs-literal}\n",
    )
    .unwrap();
    let read = read::get_request(&f.app(), &f.id, "r.http.yaml").unwrap();

    let done = update_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "path": "r.http.yaml", "revision": read["revision"],
            "name": "Renamed", "content": {"url": "https://h/b"}
        })),
    )
    .unwrap();

    let text = fs::read_to_string(f.file("r.http.yaml")).unwrap();
    assert!(text.contains("zzs-literal") && text.contains("https://h/b"));
    assert!(text.contains("name: Renamed"));
    assert!(!done.to_string().contains("zzs-literal"));
    assert_eq!(done["path"], "r.http.yaml");
    assert_ne!(done["revision"], read["revision"]);
}

#[test]
fn a_stale_revision_writes_nothing() {
    let f = fixture();
    let made = request(&f, "R", json!({})).unwrap();
    let path = "r.http.yaml";
    change(&f, path, &made["revision"], json!({"url": "https://h/1"})).unwrap();

    let error = change(&f, path, &made["revision"], json!({"url": "https://h/2"})).unwrap_err();

    assert_eq!(error.code, ErrorCode::Conflict);
    assert!(fs::read_to_string(f.file(path))
        .unwrap()
        .contains("https://h/1"));
}

#[test]
fn scripts_in_an_untrusted_collection_are_saved_with_a_warning() {
    let f = fixture();
    let mut store = Store::open_existing(&f.app()).unwrap();
    store.set_scripts_trusted(&f.id, false).unwrap();

    let made = request(&f, "R", json!({"scripts": {"pre_request": "pm.x = 1;"}})).unwrap();

    assert!(made["warnings"].to_string().contains("do not run"));
    assert!(!store_trusts(&f));
}

fn store_trusts(f: &Fixture) -> bool {
    Store::open_existing(&f.app())
        .unwrap()
        .scripts_trusted(&f.id)
}

#[test]
fn unknown_arguments_are_refused() {
    let extra = json!({"name": "A", "parent_folder": "/tmp", "force": true});

    assert!(serde_json::from_value::<CreateCollectionArgs>(extra).is_err());
}
