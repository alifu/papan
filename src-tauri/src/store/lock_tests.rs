//! Two `Store`s over one app data dir stand in for the app and the MCP server.

use std::path::PathBuf;

use crate::error::ErrorCode;
use crate::store::env_model::{VarEntry, VarTable};
use crate::store::fsio;
use crate::store::types::{
    RequestContent, RequestKind, RequestLocation, ScriptTarget, Scripts, TreeChange,
};
use crate::store::Store;

const REGISTRY_FILE: &str = "collections.json";
const TRUST_FILE: &str = "untrusted-collections.json";

struct Fixture {
    work: tempfile::TempDir,
    app: Store,
    mcp: Store,
}

impl Fixture {
    fn data(&self) -> PathBuf {
        self.work.path().join("data")
    }

    fn reopened(&self) -> Store {
        Store::new(&self.data()).unwrap()
    }
}

fn fixture() -> Fixture {
    let work = tempfile::tempdir().unwrap();
    let data = work.path().join("data");
    Fixture {
        app: Store::new(&data).unwrap(),
        mcp: Store::new(&data).unwrap(),
        work,
    }
}

fn create(store: &mut Store, parent: &std::path::Path, name: &str) -> String {
    store.create_collection(parent, name).unwrap().collection.id
}

/// One collection both stores know, with one request.
fn shared() -> (Fixture, String, RequestLocation) {
    let mut f = fixture();
    let id = create(&mut f.app, f.work.path(), "C");
    let TreeChange { path, .. } = f
        .app
        .create_request(&id, "", "R", RequestKind::Http)
        .unwrap();
    f.mcp.list_collections();
    let location = RequestLocation::Collection {
        collection_id: id.clone(),
        path: path.unwrap(),
    };
    (f, id, location)
}

fn table(name: &str) -> VarTable {
    VarTable::from([(name.to_string(), VarEntry::new("v".into(), true, false))])
}

#[test]
fn collections_added_by_two_stores_at_once_are_all_kept() {
    let Fixture { work, app, mcp } = fixture();
    let parent = work.path();

    std::thread::scope(|scope| {
        for (mut store, prefix) in [(app, "a"), (mcp, "b")] {
            scope.spawn(move || {
                for index in 0..5 {
                    create(&mut store, parent, &format!("{prefix}{index}"));
                }
            });
        }
    });

    let ids = Store::new(&parent.join("data")).unwrap().collection_ids();
    assert_eq!(ids.len(), 10);
}

#[test]
fn listing_shows_a_collection_the_other_store_added() {
    let mut f = fixture();
    let id = create(&mut f.mcp, f.work.path(), "New");

    let listed = f.app.list_collections();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].collection.id, id);
}

#[test]
fn closing_from_a_stale_store_keeps_the_other_stores_collection() {
    let mut f = fixture();
    let old = create(&mut f.app, f.work.path(), "Old");
    let new = create(&mut f.mcp, f.work.path(), "New");

    f.app.close_collection(&old).unwrap();

    assert_eq!(f.reopened().collection_ids(), [new]);
}

#[test]
fn trust_changes_of_two_stores_are_both_kept() {
    let mut f = fixture();
    let a = create(&mut f.app, f.work.path(), "A");
    let b = create(&mut f.app, f.work.path(), "B");
    f.mcp.list_collections();

    f.app.set_scripts_trusted(&a, false).unwrap();
    f.mcp.set_scripts_trusted(&b, false).unwrap();

    let reopened = f.reopened();
    assert!(!reopened.scripts_trusted(&a));
    assert!(!reopened.scripts_trusted(&b));
}

#[test]
fn a_malformed_registry_is_not_overwritten() {
    let mut f = fixture();
    let id = create(&mut f.app, f.work.path(), "A");
    let file = f.data().join(REGISTRY_FILE);
    fsio::write_atomic(&file, b"{not json").unwrap();

    let added = f.app.create_collection(f.work.path(), "B").unwrap_err();
    let closed = f.app.close_collection(&id).unwrap_err();

    assert_eq!(added.code, ErrorCode::InvalidInput);
    assert_eq!(closed.code, ErrorCode::InvalidInput);
    assert_eq!(fsio::read_bounded(&file).unwrap(), b"{not json");
    assert_eq!(f.app.list_collections().len(), 1, "the loaded list stays");
}

#[test]
fn a_malformed_trust_file_is_not_overwritten() {
    let mut f = fixture();
    let id = create(&mut f.app, f.work.path(), "A");
    f.app.set_scripts_trusted(&id, false).unwrap();
    let file = f.data().join(TRUST_FILE);
    fsio::write_atomic(&file, b"{not json").unwrap();

    let error = f.app.set_scripts_trusted(&id, true).unwrap_err();
    f.app.list_collections();

    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert_eq!(fsio::read_bounded(&file).unwrap(), b"{not json");
    assert!(!f.app.scripts_trusted(&id));
}

#[test]
fn a_clone_that_cannot_be_distrusted_is_not_left_open() {
    let mut f = fixture();
    let id = create(&mut f.app, f.work.path(), "A");
    f.app.close_collection(&id).unwrap();
    fsio::write_atomic(&f.data().join(TRUST_FILE), b"{not json").unwrap();

    let result = f.app.open_untrusted(&f.work.path().join("a"));

    assert!(result.is_err());
    assert!(f.reopened().collection_ids().is_empty());
}

#[test]
fn a_clone_opens_untrusted() {
    let mut f = fixture();
    let id = create(&mut f.app, f.work.path(), "A");
    f.app.close_collection(&id).unwrap();

    let tree = f.app.open_untrusted(&f.work.path().join("a")).unwrap();

    assert!(!tree.collection.scripts_trusted);
    assert!(!f.reopened().scripts_trusted(&tree.collection.id));
}

#[test]
fn nested_exclusive_does_not_deadlock_and_holds_until_the_outer_guard_drops() {
    let (mut f, id, _) = shared();

    let outer = f.app.exclusive().unwrap();
    f.app.create_folder(&id, "", "F").unwrap();
    let blocked = f.mcp.exclusive().is_err();
    drop(outer);

    assert!(blocked);
    assert!(f.mcp.exclusive().is_ok());
}

#[test]
fn every_change_times_out_while_another_store_holds_the_lock() {
    let (f, id, location) = shared();
    let Fixture { work, mut app, mcp } = f;
    let root = work.path().join("c");
    let data = work.path().join("data");
    let target = ScriptTarget::Collection {
        collection_id: id.clone(),
    };
    let before = app.collection(&id).unwrap().fingerprint();
    let guard = mcp.exclusive().unwrap();

    let results = [
        app.write_request(&location, &RequestContent::new("GET", "x")),
        app.write_collection_variables(&id, table("a")),
        app.write_scripts(&target, &Scripts::default()),
        app.write_globals(table("g")),
        app.set_scripts_trusted(&id, false),
        app.close_collection(&id),
        app.create_collection(work.path(), "Other").map(|_| ()),
    ];

    for result in results {
        let error = result.unwrap_err();
        assert_eq!(error.code, ErrorCode::Io);
        assert!(error.message.contains("busy"), "{error}");
    }
    assert_eq!(app.collection(&id).unwrap().fingerprint(), before);
    assert!(root.exists());
    assert!(!work.path().join("other").exists());
    assert!(!data.join("globals.yaml").exists());
    drop(guard);
    app.write_globals(table("g")).unwrap();
}

#[test]
fn an_outside_write_followed_by_an_own_write_still_reports_a_change() {
    let own_writes: [fn(&mut Store, &str, &RequestLocation); 3] = [
        |store, _, location| {
            store
                .write_request(location, &RequestContent::new("GET", "https://own"))
                .unwrap();
        },
        |store, id, _| store.write_collection_variables(id, table("own")).unwrap(),
        |store, id, _| {
            let target = ScriptTarget::Collection {
                collection_id: id.to_string(),
            };
            store.write_scripts(&target, &Scripts::default()).unwrap();
        },
    ];
    for own_write in own_writes {
        let (mut f, id, location) = shared();
        f.mcp.create_folder(&id, "", "Outside").unwrap();

        own_write(&mut f.app, &id, &location);

        assert!(f.app.refresh_fingerprint(&id));
        own_write(&mut f.app, &id, &location);
        assert!(!f.app.refresh_fingerprint(&id), "own writes stay silent");
    }
}
