use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::store::env_model::{VarEntry, VarTable};
use crate::store::types::{Auth, KeyValue, RequestContent, RequestKind};

struct Fixture {
    dir: TempDir,
    id: String,
    request: String,
}

impl Fixture {
    fn app_data(&self) -> PathBuf {
        self.dir.path().join("app")
    }
}

fn fixture() -> Fixture {
    let dir = TempDir::new().unwrap();
    let mut store = Store::new(&dir.path().join("app")).unwrap();
    let tree = store.create_collection(dir.path(), "Demo").unwrap();
    let id = tree.collection.id;
    let request = store
        .create_request(&id, "", "Get users", RequestKind::Http)
        .unwrap()
        .path
        .unwrap();
    Fixture { dir, id, request }
}

#[test]
fn lists_open_collections_with_their_requests() {
    let f = fixture();

    let listed = list_collections(&f.app_data()).unwrap();

    assert_eq!(listed[0]["collection"]["name"], "Demo");
    assert_eq!(listed[0]["children"][0]["name"], "Get users");
}

#[test]
fn lists_nothing_when_no_collection_is_open() {
    let dir = TempDir::new().unwrap();

    assert_eq!(list_collections(dir.path()).unwrap(), json!([]));
}

#[test]
fn creates_nothing_when_the_app_data_folder_is_missing() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("app");

    let error = list_collections(&missing).unwrap_err();

    assert!(error.to_string().contains("no data"), "{error}");
    assert!(get_request(&missing, "id", "a.http.yaml").is_err());
    assert!(list_environments(&missing, "id").is_err());
    assert!(get_environment(&missing, "id", "dev").is_err());
    assert!(!missing.exists());
}

#[test]
fn does_not_create_the_scratch_folder() {
    let dir = TempDir::new().unwrap();

    list_collections(dir.path()).unwrap();

    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn never_returns_literal_secrets_of_a_request_file() {
    let f = fixture();
    let content = RequestContent {
        auth: Auth::Bearer {
            token: "literal-token".into(),
        },
        headers: vec![KeyValue {
            name: "Authorization".into(),
            value: "Bearer literal-header".into(),
            enabled: true,
        }],
        ..RequestContent::new("GET", "https://example.test/users")
    };
    // A hand-written or cloned file can hold literals that the app would not have saved.
    let store = Store::new(&f.app_data()).unwrap();
    let collection = store.collection(&f.id).unwrap();
    collection.write_request(&f.request, &content).unwrap();

    let found = get_request(&f.app_data(), &f.id, &f.request).unwrap();

    assert_eq!(found["content"]["url"], "https://example.test/users");
    assert!(!found.to_string().contains("literal-"));
}

#[test]
fn lists_environments_and_hides_secret_values() {
    let f = fixture();
    let mut store = Store::new(&f.app_data()).unwrap();
    let env = store.create_environment(&f.id, "Dev").unwrap();
    let variables = VarTable::from([
        (
            "base_url".into(),
            VarEntry::new("http://localhost".into(), true, false),
        ),
        ("api_key".into(), VarEntry::new("hidden".into(), true, true)),
    ]);
    store
        .write_environment_variables(&f.id, &env, variables)
        .unwrap();

    let listed = list_environments(&f.app_data(), &f.id).unwrap();
    let found = get_environment(&f.app_data(), &f.id, &env).unwrap();

    assert_eq!(listed["environments"][0]["name"], "Dev");
    assert_eq!(found["variables"]["base_url"]["value"], "http://localhost");
    assert_eq!(found["variables"]["api_key"]["secret"], true);
    assert!(found["variables"]["api_key"].get("value").is_none());
}

#[test]
fn reports_a_collection_that_is_not_open() {
    let f = fixture();

    let error = get_request(&f.app_data(), "nope", &f.request).unwrap_err();

    assert_eq!(error.to_string(), "That collection is not open.");
}

#[test]
fn rejects_a_request_path_outside_the_collection() {
    let f = fixture();

    assert!(get_request(&f.app_data(), &f.id, "../../secrets.yaml").is_err());
}
