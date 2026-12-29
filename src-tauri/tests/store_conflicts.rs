//! The app and another process writing at once (plan 14b step 2): a collection registered
//! elsewhere shows up, and a save from a stale copy is a `Conflict` that writes nothing.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use papan_lib::error::ErrorCode;
use papan_lib::store::types::{
    Auth, RequestContent, RequestKind, RequestLocation, ScriptTarget, Scripts,
};
use papan_lib::store::{watcher, Store};
use papan_lib::vars::types::{SecretEdit, VarScope, VariableInput};
use papan_lib::vars::vault::MemoryVault;
use papan_lib::vars::VarsService;

struct Fixture {
    temp: tempfile::TempDir,
    app: Store,
    /// Stands in for the MCP process.
    other: Store,
    id: String,
    location: RequestLocation,
}

fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let mut app = Store::new(&temp.path().join("app")).unwrap();
    let tree = app.create_collection(temp.path(), "C").unwrap();
    let id = tree.collection.id;
    let path = app
        .create_request(&id, "", "R", RequestKind::Http)
        .unwrap()
        .path
        .unwrap();
    let other = Store::new(&temp.path().join("app")).unwrap();
    Fixture {
        location: RequestLocation::Collection {
            collection_id: id.clone(),
            path,
        },
        temp,
        app,
        other,
        id,
    }
}

impl Fixture {
    fn file(&self) -> PathBuf {
        let RequestLocation::Collection { path, .. } = &self.location else {
            unreachable!()
        };
        self.temp.path().join("c/requests").join(path)
    }

    fn loaded(&mut self) -> RequestContent {
        self.app.read_request(&self.location).unwrap().content
    }
}

fn with_url(content: &RequestContent, url: &str) -> RequestContent {
    RequestContent {
        url: url.into(),
        ..content.clone()
    }
}

#[test]
fn a_collection_registered_elsewhere_is_reported_once_and_watched() {
    let mut f = fixture();
    f.app.list_collections();
    assert!(!f.app.refresh_registry());

    let theirs = f.other.create_collection(f.temp.path(), "Theirs").unwrap();
    // An app change in between re-reads the registry; it must not hide the new entry.
    let mine = f.app.create_collection(f.temp.path(), "Mine").unwrap();
    f.app.close_collection(&mine.collection.id).unwrap();

    assert!(f.app.refresh_registry());
    assert!(!f.app.refresh_registry());
    let watched: Vec<String> = f.app.watch_targets().into_iter().map(|t| t.0).collect();
    assert!(watched.contains(&theirs.collection.id));
}

#[test]
fn the_app_data_watcher_reports_a_new_collection() {
    let mut f = fixture();
    f.app.list_collections();
    let app_data = f.app.app_data().to_path_buf();
    let store = Arc::new(Mutex::new(f.app));
    let (sender, events) = channel();
    let on_change = move || {
        let _ = sender.send(());
    };
    let _watcher = watcher::watch_registry(&app_data, store, on_change, || {}).unwrap();

    f.other.create_collection(f.temp.path(), "Theirs").unwrap();

    events
        .recv_timeout(Duration::from_secs(5))
        .expect("no event for a new collection");
}

#[test]
fn a_stale_request_save_conflicts_and_leaves_the_file() {
    let mut f = fixture();
    let loaded = f.loaded();
    let theirs = with_url(&loaded, "http://theirs");
    f.other.write_request(&f.location, &theirs).unwrap();
    let disk = fs::read(f.file()).unwrap();

    let error = f
        .app
        .write_request_if(
            &f.location,
            &with_url(&loaded, "http://mine"),
            Some(&loaded),
        )
        .unwrap_err();

    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(fs::read(f.file()).unwrap(), disk);
}

#[test]
fn a_current_copy_or_no_expectation_saves() {
    let mut f = fixture();
    let loaded = f.loaded();
    let mine = with_url(&loaded, "http://mine");

    f.app
        .write_request_if(&f.location, &mine, Some(&loaded))
        .unwrap();
    f.other
        .write_request(&f.location, &with_url(&loaded, "http://theirs"))
        .unwrap();
    f.app.write_request_if(&f.location, &mine, None).unwrap();

    assert_eq!(f.loaded().url, "http://mine");
}

#[test]
fn a_session_secret_in_the_loaded_copy_is_not_a_conflict() {
    let mut f = fixture();
    let typed = RequestContent {
        auth: Auth::Bearer {
            token: "literal-token".into(),
        },
        ..f.loaded()
    };
    f.app.write_request(&f.location, &typed).unwrap();
    let loaded = f.loaded();

    f.app
        .write_request_if(
            &f.location,
            &with_url(&loaded, "http://mine"),
            Some(&loaded),
        )
        .unwrap();
    // The editor keeps what it typed as its base, not what a read gives back.
    f.app
        .write_request_if(&f.location, &typed, Some(&with_url(&typed, "http://mine")))
        .unwrap();
}

#[test]
fn a_session_secret_survives_an_outside_edit_and_the_next_checked_save() {
    let mut f = fixture();
    let typed = RequestContent {
        auth: Auth::Bearer {
            token: "literal-token".into(),
        },
        ..with_url(&f.loaded(), "http://host/a")
    };
    f.app.write_request(&f.location, &typed).unwrap();
    let theirs = with_url(
        &f.other.read_request(&f.location).unwrap().content,
        "http://host/b",
    );
    f.other.write_request(&f.location, &theirs).unwrap();

    let stale = f
        .app
        .write_request_if(&f.location, &typed, Some(&typed))
        .unwrap_err();
    let reloaded = f.loaded();
    let mine = with_url(&reloaded, "http://host/c");
    f.app
        .write_request_if(&f.location, &mine, Some(&reloaded))
        .unwrap();

    assert_eq!(stale.code, ErrorCode::Conflict);
    assert_eq!(reloaded, with_url(&typed, "http://host/b"));
    assert_eq!(f.loaded(), with_url(&typed, "http://host/c"));
    assert!(!fs::read_to_string(f.file())
        .unwrap()
        .contains("literal-token"));
}

fn scripts(pre: &str) -> Scripts {
    Scripts {
        enabled: true,
        pre_request: pre.into(),
        post_response: String::new(),
    }
}

#[test]
fn a_stale_scripts_save_conflicts_and_leaves_the_scripts() {
    let mut f = fixture();
    let target = ScriptTarget::Collection {
        collection_id: f.id.clone(),
    };
    let loaded = f.app.read_scripts(&target).unwrap();
    f.other
        .write_scripts(&target, &scripts("theirs();"))
        .unwrap();

    let error = f
        .app
        .write_scripts_if(&target, &scripts("mine();"), Some(&loaded))
        .unwrap_err();

    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(f.app.read_scripts(&target).unwrap(), scripts("theirs();"));
    f.app
        .write_scripts_if(&target, &scripts("mine();"), Some(&scripts("theirs();")))
        .unwrap();
    assert_eq!(f.app.read_scripts(&target).unwrap(), scripts("mine();"));
}

fn variable(value: &str) -> VariableInput {
    VariableInput {
        name: "host".into(),
        previous_name: None,
        value: value.into(),
        current: None,
        enabled: true,
        secret: false,
        secret_edit: SecretEdit::Keep,
    }
}

#[test]
fn a_stale_variables_save_conflicts_and_leaves_the_table() {
    let mut f = fixture();
    let vars = VarsService::new(Arc::new(MemoryVault::default()));
    let scope = VarScope::Collection {
        collection_id: f.id.clone(),
    };
    let loaded = vars.read_variables(&f.app, &scope).unwrap();
    vars.write_variables(&mut f.other, &scope, &[variable("theirs")])
        .unwrap();

    let error = vars
        .write_variables_if(&mut f.app, &scope, &[variable("mine")], Some(&loaded))
        .unwrap_err();

    assert_eq!(error.code, ErrorCode::Conflict);
    let disk = vars.read_variables(&f.app, &scope).unwrap();
    assert_eq!(disk[0].value, "theirs");
    vars.write_variables_if(&mut f.app, &scope, &[variable("mine")], Some(&disk))
        .unwrap();
    assert_eq!(
        vars.read_variables(&f.app, &scope).unwrap()[0].value,
        "mine"
    );
}
