//! The pending list, and what confirming it moves. Nothing here touches the system Trash:
//! `bin` moves items into a temp folder instead.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::*;
use crate::store::types::RequestKind;

struct Fixture {
    dir: TempDir,
    store: Store,
    id: String,
    root: PathBuf,
    trashed: RefCell<Vec<PathBuf>>,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::new(&dir.path().join("app")).unwrap();
    let tree = store.create_collection(dir.path(), "Demo").unwrap();
    let root = PathBuf::from(&tree.collection.path);
    Fixture {
        store,
        id: tree.collection.id,
        root,
        dir,
        trashed: RefCell::new(Vec::new()),
    }
}

fn request(path: &str) -> RemovalTarget {
    RemovalTarget::Request { path: path.into() }
}

fn folder(path: &str) -> RemovalTarget {
    RemovalTarget::Folder { path: path.into() }
}

impl Fixture {
    fn add_request(&mut self, parent: &str, name: &str) -> String {
        let change = self
            .store
            .create_request(&self.id, parent, name, RequestKind::Http);
        change.unwrap().path.unwrap()
    }

    fn add_folder(&mut self, name: &str) -> String {
        let change = self.store.create_folder(&self.id, "", name);
        change.unwrap().path.unwrap()
    }

    fn mark(&mut self, target: RemovalTarget) -> PendingRemoval {
        self.store
            .mark_for_removal(&self.id, std::slice::from_ref(&target))
            .unwrap();
        let pending = self.store.pending_removals().unwrap();
        pending.into_iter().find(|p| p.target == target).unwrap()
    }

    fn pending(&self) -> Vec<PendingRemoval> {
        self.store.pending_removals().unwrap()
    }

    fn confirm(&mut self, chosen: &[PendingRemoval]) -> RemovalOutcome {
        let bin = self.dir.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let trashed = &self.trashed;
        let choices: Vec<RemovalChoice> = chosen.iter().map(PendingRemoval::choice).collect();
        let trash = |path: &Path| {
            let place = bin.join(trashed.borrow().len().to_string());
            fs::rename(path, place).unwrap();
            trashed.borrow_mut().push(path.to_path_buf());
            Ok(())
        };
        self.store.remove_marked(&choices, &trash).unwrap()
    }

    fn file(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.file(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

#[test]
fn marking_lists_the_item_and_removes_nothing() {
    let mut f = fixture();
    let path = f.add_request("", "Login");

    let marked = f.mark(request(&path));
    f.store.mark_for_removal(&f.id, &[request(&path)]).unwrap();

    assert_eq!(marked.name, "Login");
    assert_eq!(marked.collection_name, "Demo");
    assert_eq!(marked.state, RemovalState::Ready);
    assert_eq!(f.pending().len(), 1);
    assert!(f.file("requests/login.http.yaml").is_file());
}

#[test]
fn confirming_trashes_only_the_chosen_items() {
    let mut f = fixture();
    let login = f.add_request("", "Login");
    let logout = f.add_request("", "Logout");
    let chosen = f.mark(request(&login));
    f.mark(request(&logout));

    let done = f.confirm(&[chosen]);

    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.removed.len(), 1);
    assert!(!f.file("requests/login.http.yaml").exists());
    assert!(f.file("requests/logout.http.yaml").is_file());
    assert_eq!(f.pending().len(), 1);
}

#[test]
fn a_changed_item_needs_to_be_confirmed_again() {
    let mut f = fixture();
    let path = f.add_request("", "Login");
    let old = f.mark(request(&path));
    f.store.rename_node(&f.id, &path, "login").unwrap();

    let shown = f.pending().remove(0);
    let refused = f.confirm(std::slice::from_ref(&shown));

    assert_eq!(shown.state, RemovalState::Changed);
    assert_eq!(refused.failed.len(), 1);
    assert!(f.file("requests/login.http.yaml").is_file());
    // A choice made before the change cannot confirm it either.
    assert!(f.store.reconfirm_removal(&old.choice()).is_err());

    f.store.reconfirm_removal(&shown.choice()).unwrap();
    let again = f.pending().remove(0);
    assert_eq!(again.state, RemovalState::Ready);
    assert!(f.confirm(&[again]).failed.is_empty());
    assert!(!f.file("requests/login.http.yaml").exists());
}

#[test]
fn an_item_changed_after_it_was_shown_is_not_removed() {
    let mut f = fixture();
    let path = f.add_request("", "Login");
    let shown = f.mark(request(&path));
    f.store.rename_node(&f.id, &path, "login").unwrap();

    let done = f.confirm(&[shown]);

    assert_eq!(done.failed.len(), 1);
    assert!(f.file("requests/login.http.yaml").is_file());
}

#[test]
fn marking_again_does_not_accept_a_change() {
    let mut f = fixture();
    let path = f.add_request("", "Login");
    f.mark(request(&path));
    f.store.rename_node(&f.id, &path, "login").unwrap();

    f.store.mark_for_removal(&f.id, &[request(&path)]).unwrap();

    assert_eq!(f.pending()[0].state, RemovalState::Changed);
}

#[test]
fn folders_and_environments_go_with_their_content() {
    let mut f = fixture();
    let users = f.add_folder("Users");
    f.add_request(&users, "Get");
    let env = f.store.create_environment(&f.id, "Dev").unwrap();
    let inner = f.mark(request("users/get.http.yaml"));
    let outer = f.mark(folder(&users));
    let dev = f.mark(RemovalTarget::Environment { env });

    let done = f.confirm(&[inner, outer, dev]);

    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert!(!f.file("requests/users").exists());
    assert!(!f.file("environments/dev.env.yaml").exists());
    assert!(f.pending().is_empty());
}

#[test]
fn a_folder_keeps_files_that_are_not_papans() {
    let mut f = fixture();
    let users = f.add_folder("Users");
    f.add_request(&users, "Get");
    f.write("requests/users/notes.txt", "mine");

    let marked = f.mark(folder(&users));
    f.confirm(std::slice::from_ref(&marked));

    assert!(marked.keeps_other_files);
    assert!(f.file("requests/users/notes.txt").is_file());
    assert!(!f.file("requests/users/get.http.yaml").exists());
}

#[test]
fn a_collection_of_only_papan_files_goes_as_one_folder() {
    let mut f = fixture();
    f.add_request("", "Get");
    f.write(".DS_Store", "finder");
    let request = f.mark(request("get.http.yaml"));
    let whole = f.mark(RemovalTarget::Collection);

    let done = f.confirm(&[request, whole]);

    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(*f.trashed.borrow(), vec![f.root.clone()]);
    assert!(f.store.collection_ids().is_empty());
    assert!(f.pending().is_empty());
}

#[test]
fn a_collection_in_a_shared_folder_loses_only_its_papan_files() {
    let mut f = fixture();
    f.add_request("", "Get");
    f.write("journeys/smoke.journey.yaml", "name: smoke");
    let others = [
        "main.rs",
        ".git/HEAD",
        "environments/.env",
        "journeys/users.csv",
        "protos/a.proto",
        "src/requests.http.yaml",
    ];
    others.iter().for_each(|rel| f.write(rel, "mine"));

    let whole = f.mark(RemovalTarget::Collection);
    let done = f.confirm(std::slice::from_ref(&whole));

    assert!(whole.keeps_other_files);
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    for rel in others {
        assert!(f.file(rel).is_file(), "{rel}");
    }
    for rel in [
        "papan.collection.yaml",
        "requests",
        "journeys/smoke.journey.yaml",
    ] {
        assert!(!f.file(rel).exists(), "{rel}");
    }
    assert!(f.store.collection_ids().is_empty());
}

#[cfg(unix)]
#[test]
fn links_are_never_followed_or_removed() {
    let mut f = fixture();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("x.http.yaml"), "keep").unwrap();
    let users = f.add_folder("Users");
    let link = f.file("requests/users/link");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();

    assert!(f
        .store
        .mark_for_removal(&f.id, &[request("users/link/x.http.yaml")])
        .is_err());
    assert!(f
        .store
        .mark_for_removal(&f.id, &[folder("users/link")])
        .is_err());
    let marked = f.mark(folder(&users));
    f.confirm(&[marked]);

    assert!(outside.path().join("x.http.yaml").is_file());
    assert!(fs::symlink_metadata(link).is_ok());
}

#[cfg(unix)]
#[test]
fn a_folder_swapped_for_a_link_after_marking_is_not_followed() {
    let mut f = fixture();
    let users = f.add_folder("Users");
    f.add_request(&users, "Get");
    let marked = f.mark(request("users/get.http.yaml"));
    let moved = f.dir.path().join("moved");
    fs::rename(f.file("requests/users"), &moved).unwrap();
    std::os::unix::fs::symlink(&moved, f.file("requests/users")).unwrap();

    let done = f.confirm(&[marked]);

    assert_eq!(done.failed.len(), 1);
    assert!(moved.join("get.http.yaml").is_file());
}

#[test]
fn only_items_of_an_open_collection_can_be_marked() {
    let mut f = fixture();
    let path = f.add_request("", "Get");
    let hostile = [
        request("missing.http.yaml"),
        request("../papan.collection.yaml"),
        folder(""),
        folder(&path),
        RemovalTarget::Environment { env: "../x".into() },
    ];
    for target in hostile {
        let asked = [request(&path), target.clone()];
        assert!(
            f.store.mark_for_removal(&f.id, &asked).is_err(),
            "{target:?}"
        );
    }
    assert!(f
        .store
        .mark_for_removal("nope", &[RemovalTarget::Collection])
        .is_err());
    assert!(f.pending().is_empty());
}

#[test]
fn a_gone_item_can_only_be_dismissed() {
    let mut f = fixture();
    let path = f.add_request("", "Get");
    f.mark(request(&path));
    f.store.delete_node(&f.id, &path).unwrap();

    let gone = f.pending().remove(0);
    let done = f.confirm(std::slice::from_ref(&gone));

    assert_eq!(gone.state, RemovalState::Gone);
    assert_eq!(done.failed.len(), 1);
    f.store.dismiss_removals(&[gone.id]).unwrap();
    assert!(f.pending().is_empty());
}

#[test]
fn a_failing_trash_keeps_the_item_listed() {
    let mut f = fixture();
    let path = f.add_request("", "Get");
    let choice = f.mark(request(&path)).choice();
    let trash = |_: &Path| Err(AppError::internal("No Trash here."));

    let done = f.store.remove_marked(&[choice], &trash).unwrap();

    assert_eq!(done.failed[0].message, "No Trash here.");
    assert_eq!(f.pending().len(), 1);
}

#[test]
fn an_unreadable_list_is_never_overwritten() {
    let mut f = fixture();
    let list = f.store.app_data().join("removals.json");
    fs::write(&list, "{").unwrap();

    assert!(f
        .store
        .mark_for_removal(&f.id, &[RemovalTarget::Collection])
        .is_err());
    assert!(f.store.pending_removals().is_err());
    assert_eq!(fs::read_to_string(list).unwrap(), "{");
}

#[path = "removals_review_tests.rs"]
mod review;
