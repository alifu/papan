//! Folder and collection scripts, read and written through the tools.

use std::fs;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use super::*;
use crate::error::{AppError, ErrorCode};
use crate::mcp::write_scripts::get_scripts;

fn scripts(f: &Fixture, folder: Option<&str>) -> Value {
    get_scripts(
        &f.app(),
        args(json!({"collection_id": f.id, "folder": folder})),
    )
    .unwrap()
}

fn folder(f: &Fixture, scripts: Value) -> Result<Value, AppError> {
    create_folder(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "Users", "scripts": scripts})),
    )
}

fn change_folder(f: &Fixture, revision: &Value, scripts: Value) -> Result<Value, AppError> {
    update_folder(
        &f.app(),
        args(json!({
            "collection_id": f.id, "path": "users", "revision": revision, "scripts": scripts
        })),
    )
}

fn change_collection(f: &Fixture, revision: &Value, scripts: Value) -> Result<Value, AppError> {
    update_collection(
        &f.app(),
        args(json!({"collection_id": f.id, "revision": revision, "scripts": scripts})),
    )
}

#[test]
fn a_new_folder_holds_its_scripts() {
    let f = fixture();

    let made = folder(&f, json!({"pre_request": "a();"})).unwrap();

    let read = scripts(&f, Some("users"));
    assert_eq!(read["scripts"]["pre_request"], "a();");
    assert_eq!(read["scripts"]["enabled"], true);
    assert_eq!(made["revision"], read["revision"]);
}

#[test]
fn the_unsent_phase_is_kept() {
    let f = fixture();
    folder(&f, json!({"pre_request": "a();"})).unwrap();
    let revision = scripts(&f, Some("users"))["revision"].clone();
    let done = change_folder(&f, &revision, json!({"post_response": "b();"})).unwrap();

    let read = scripts(&f, Some("users"));
    assert_eq!(read["scripts"]["pre_request"], "a();");
    assert_eq!(read["scripts"]["post_response"], "b();");
    assert_eq!(done["revision"], read["revision"]);

    let revision = scripts(&f, None)["revision"].clone();
    change_collection(&f, &revision, json!({"pre_request": "c();"})).unwrap();
    let revision = scripts(&f, None)["revision"].clone();
    change_collection(&f, &revision, json!({"post_response": "d();"})).unwrap();
    assert_eq!(scripts(&f, None)["scripts"]["pre_request"], "c();");
    assert_eq!(scripts(&f, None)["scripts"]["post_response"], "d();");
}

#[test]
fn scripts_need_a_current_revision() {
    let f = fixture();
    folder(&f, json!({})).unwrap();
    let old = scripts(&f, Some("users"))["revision"].clone();
    change_folder(&f, &old, json!({"pre_request": "a();"})).unwrap();

    let stale = change_folder(&f, &old, json!({"pre_request": "b();"})).unwrap_err();
    let missing = change_folder(&f, &json!(null), json!({"pre_request": "b();"})).unwrap_err();
    let collection = change_collection(&f, &json!("nope"), json!({})).unwrap_err();

    assert_eq!(stale.code, ErrorCode::Conflict);
    assert_eq!(missing.code, ErrorCode::InvalidInput);
    assert_eq!(collection.code, ErrorCode::Conflict);
    assert_eq!(scripts(&f, Some("users"))["scripts"]["pre_request"], "a();");
}

#[test]
fn a_disabled_script_stays_off() {
    let f = fixture();
    folder(&f, json!({"pre_request": "a();", "enabled": false})).unwrap();
    let revision = scripts(&f, Some("users"))["revision"].clone();

    let error = change_folder(&f, &revision, json!({"enabled": true})).unwrap_err();

    assert!(error.message.contains("Papan"), "{error}");
    assert_eq!(scripts(&f, Some("users"))["scripts"]["enabled"], false);
}

#[test]
fn a_hidden_script_is_kept_and_cannot_be_replaced() {
    let f = fixture();
    let path = f.dir.path().join("demo/papan.collection.yaml");
    let text = fs::read_to_string(&path).unwrap()
        + "scripts:\n  pre_request: \"const token = 'zzs-literal';\"\n";
    fs::write(&path, text).unwrap();
    let read = scripts(&f, None);
    assert!(!read.to_string().contains("zzs-literal"));

    let revision = &read["revision"];
    change_collection(&f, revision, json!({"pre_request": "<hidden>"})).unwrap();
    assert!(change_collection(&f, revision, json!({"pre_request": "a();"})).is_err());

    assert!(fs::read_to_string(&path).unwrap().contains("zzs-literal"));
}

#[test]
fn a_new_literal_in_a_script_leaves_nothing() {
    let f = fixture();

    let error = folder(&f, json!({"pre_request": "const token = 'zzs-literal';"}));

    assert!(error.is_err());
    assert!(!f.dir.path().join("demo/requests/users").exists());
}

#[test]
fn an_untrusted_collection_warns_and_stays_untrusted() {
    let f = fixture();
    let mut store = Store::open_existing(&f.app()).unwrap();
    store.set_scripts_trusted(&f.id, false).unwrap();
    let trust = || {
        let mut files: Vec<_> = fs::read_dir(f.app())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().contains("trust"))
            .map(|path| fs::read_to_string(path).unwrap())
            .collect();
        files.sort();
        files
    };
    let before = trust();
    assert!(!before.is_empty());

    let made = folder(&f, json!({"pre_request": "a();"})).unwrap();
    let revision = scripts(&f, None)["revision"].clone();
    let done = change_collection(&f, &revision, json!({"pre_request": "a();"})).unwrap();

    assert!(made["warnings"].to_string().contains("do not run"));
    assert!(done["warnings"].to_string().contains("do not run"));
    assert_eq!(trust(), before);
}

#[test]
fn a_script_over_256_kib_is_refused() {
    let f = fixture();
    let large = "a".repeat(256 * 1024 + 1);

    assert!(folder(&f, json!({"pre_request": large})).is_err());
    assert!(!f.dir.path().join("demo/requests/users").exists());
    let revision = scripts(&f, None)["revision"].clone();
    assert!(change_collection(&f, &revision, json!({"post_response": large})).is_err());
    assert_eq!(scripts(&f, None)["scripts"]["post_response"], "");
}
