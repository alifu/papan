//! Merges written through `Store::update_request`: what the file holds afterwards.

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::super::mask::tests::{http_cases, other_cases};
use super::super::read;
use super::{merge, update, ContentPatch};
use crate::error::{AppError, ErrorCode};
use crate::store::types::{RequestDoc, RequestKind, RequestLocation};
use crate::store::Store;

struct Fixture {
    dir: TempDir,
    store: Store,
    id: String,
}

fn fixture() -> Fixture {
    let dir = TempDir::new().unwrap();
    let mut store = Store::new(&dir.path().join("app")).unwrap();
    let tree = store.create_collection(dir.path(), "Demo").unwrap();
    Fixture {
        id: tree.collection.id,
        dir,
        store,
    }
}

impl Fixture {
    fn request(&mut self, name: &str, kind: RequestKind) -> String {
        let change = self.store.create_request(&self.id, "", name, kind);
        change.unwrap().path.unwrap()
    }

    fn file(&self, path: &str) -> PathBuf {
        self.dir.path().join("demo/requests").join(path)
    }

    fn update(&mut self, path: &str, content: Value) -> Result<(), AppError> {
        let patch: ContentPatch = serde_json::from_value(content).unwrap();
        let location = RequestLocation::Collection {
            collection_id: self.id.clone(),
            path: path.into(),
        };
        self.store.update_request(&location, |disk| {
            Ok(RequestDoc {
                content: merge(&disk.content, &patch)?.content,
                name: disk.name.clone(),
            })
        })
    }
}

const HAND_WRITTEN: &str = "\
# a comment
kind: http
method: GET
name: R
url: https://h/a
future: 1
auth: {type: bearer, token: zzs-literal, note: mine}
headers:
- {name: X-Api-Key, value: zzs-key, color: red}
";

#[test]
fn what_was_read_can_be_sent_back_without_changing_a_byte() {
    let mut f = fixture();
    for (index, (kind, content)) in http_cases().into_iter().chain(other_cases()).enumerate() {
        let path = f.request(&format!("case {index}"), kind);
        let collection = f.store.collection(&f.id).unwrap();
        collection.write_request(&path, &content).unwrap();
        let before = fs::read(f.file(&path)).unwrap();
        let shown = read::get_request(&f.dir.path().join("app"), &f.id, &path).unwrap();

        f.update(&path, shown["content"].clone()).unwrap();

        assert_eq!(fs::read(f.file(&path)).unwrap(), before, "case {index}");

        f.update(&path, json!({ "settings": { "timeout_ms": 7 } }))
            .unwrap();
        let after = fs::read_to_string(f.file(&path)).unwrap();
        assert!(after.contains("timeout_ms: 7"));
        assert!(after.contains("zzs"), "case {index} lost its secret");
    }
}

#[test]
fn unknown_yaml_keys_and_literals_survive_an_update() {
    let mut f = fixture();
    let path = f.request("R", RequestKind::Http);
    fs::write(f.file(&path), HAND_WRITTEN).unwrap();

    f.update(&path, json!({})).unwrap();
    assert_eq!(fs::read_to_string(f.file(&path)).unwrap(), HAND_WRITTEN);

    f.update(&path, json!({ "url": "https://h/b" })).unwrap();
    let after = fs::read_to_string(f.file(&path)).unwrap();
    for kept in [
        "https://h/b",
        "future",
        "zzs-literal",
        "note",
        "zzs-key",
        "color",
    ] {
        assert!(after.contains(kept), "{kept} is missing:\n{after}");
    }
}

#[test]
fn a_refused_update_writes_nothing() {
    let mut f = fixture();
    let path = f.request("R", RequestKind::Http);
    fs::write(f.file(&path), HAND_WRITTEN).unwrap();
    let location = RequestLocation::Collection {
        collection_id: f.id.clone(),
        path: path.clone(),
    };
    let patch = ContentPatch::default();

    let stale = f.store.update_request(&location, |disk| {
        Ok(RequestDoc {
            content: update(&disk.content, "stale", &patch)?.content,
            name: "Renamed".into(),
        })
    });

    assert_eq!(stale.unwrap_err().code, ErrorCode::Conflict);
    assert!(f.update(&path, json!({ "url": "https://evil/" })).is_err());
    // A section of another kind fails the usual validation.
    assert!(f
        .update(&path, json!({ "ws": { "subprotocols": ["a"] } }))
        .is_err());
    assert_eq!(fs::read_to_string(f.file(&path)).unwrap(), HAND_WRITTEN);
}

#[test]
fn a_new_name_is_stored_and_the_path_stays() {
    let mut f = fixture();
    let path = f.request("R", RequestKind::Http);
    let location = RequestLocation::Collection {
        collection_id: f.id.clone(),
        path: path.clone(),
    };
    let mut rename = |name: &str| {
        f.store.update_request(&location, |disk| {
            Ok(RequestDoc {
                name: name.into(),
                ..disk.clone()
            })
        })
    };

    rename(" New name ").unwrap();
    assert!(rename("  ").is_err());

    assert_eq!(f.store.read_request(&location).unwrap().name, "New name");
}
