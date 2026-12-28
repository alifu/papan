//! What the user is shown before confirming, and what still stops a move after that.

use super::*;
use crate::store::removal_changes::FileChange;

impl Fixture {
    /// Moves `chosen` like `confirm`, and runs `meanwhile` right before the first move.
    fn confirm_while(
        &mut self,
        chosen: &[PendingRemoval],
        meanwhile: impl Fn(&Path),
    ) -> RemovalOutcome {
        let bin = self.dir.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let root = self.root.clone();
        let moved = std::cell::Cell::new(0);
        let choices: Vec<RemovalChoice> = chosen.iter().map(PendingRemoval::choice).collect();
        let trash = |path: &Path| {
            if moved.get() == 0 {
                meanwhile(&root);
            }
            fs::rename(path, bin.join(moved.get().to_string())).unwrap();
            moved.set(moved.get() + 1);
            Ok(())
        };
        self.store.remove_marked(&choices, &trash).unwrap()
    }
}

#[test]
fn an_item_changed_while_others_are_moved_stays() {
    let mut f = fixture();
    let first = f.add_request("", "First");
    let second = f.add_request("", "Second");
    let chosen = [f.mark(request(&first)), f.mark(request(&second))];

    let done = f.confirm_while(&chosen, |root| {
        fs::write(root.join("requests/second.http.yaml"), "name: Mine").unwrap();
    });

    assert_eq!(done.removed.len(), 1);
    assert_eq!(done.failed.len(), 1);
    assert!(f.file("requests/second.http.yaml").is_file());
}

#[test]
fn a_folder_that_went_with_its_parent_is_done_though_other_files_keep_it() {
    let mut f = fixture();
    let users = f.add_folder("Users");
    let made = f.store.create_folder(&f.id, &users, "Admin").unwrap();
    let admin = made.path.unwrap();
    f.add_request(&admin, "Get");
    f.write("requests/users/admin/notes.txt", "mine");
    let chosen = [f.mark(folder(&admin)), f.mark(folder(&users))];

    let done = f.confirm(&chosen);

    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert_eq!(done.removed.len(), 2);
    assert!(f.file("requests/users/admin/notes.txt").is_file());
    assert!(f.pending().is_empty());
}

#[test]
fn an_item_that_vanished_meanwhile_is_done() {
    let mut f = fixture();
    let first = f.add_request("", "First");
    let second = f.add_request("", "Second");
    let chosen = [f.mark(request(&first)), f.mark(request(&second))];

    let done = f.confirm_while(&chosen, |root| {
        fs::remove_file(root.join("requests/second.http.yaml")).unwrap();
    });

    assert!(done.failed.is_empty(), "{:?}", done.failed);
}

#[cfg(unix)]
#[test]
fn an_item_that_cannot_be_looked_at_is_not_taken_for_gone() {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    let mut f = fixture();
    let first = f.add_request("", "First");
    let users = f.add_folder("Users");
    let second = f.add_request(&users, "Get");
    let chosen = [f.mark(request(&first)), f.mark(request(&second))];

    let done = f.confirm_while(&chosen, |root| mode(&root.join("requests/users"), 0o000));
    let shown = f.pending();
    mode(&f.file("requests/users"), 0o755);

    assert_eq!((done.removed.len(), done.failed.len()), (1, 1));
    assert_eq!(shown.len(), 1);
    assert_ne!(shown[0].state, RemovalState::Gone);
    assert_ne!(shown[0].state, RemovalState::Ready);
}

#[test]
fn proto_files_stay_because_papan_cannot_tell_whose_they_are() {
    let mut f = fixture();
    f.add_request("", "Get");
    f.write("protos/api/users.proto", "syntax");

    let whole = f.mark(RemovalTarget::Collection);
    let done = f.confirm(std::slice::from_ref(&whole));

    assert!(whole.keeps_other_files);
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert!(f.file("protos/api/users.proto").is_file());
    assert!(!f.file("papan.collection.yaml").exists());
}

#[test]
fn an_item_is_shown_with_its_place_on_disk_and_what_it_holds() {
    let mut f = fixture();
    let users = f.add_folder("Users");
    f.add_request(&users, "Get");
    f.add_request(&users, "List");
    f.add_request("", "Login");
    let env = f.store.create_environment(&f.id, "Dev").unwrap();
    // The assistant may name a folder after something harmless.
    let renamed = f.store.rename_node(&f.id, &users, "Old draft").unwrap();
    let users = renamed.path.unwrap();

    let shown = [
        f.mark(folder(&users)),
        f.mark(RemovalTarget::Environment { env }),
        f.mark(RemovalTarget::Collection),
    ];

    let paths = shown.each_ref().map(|item| PathBuf::from(&item.disk_path));
    assert_eq!(
        paths,
        [
            f.file("requests").join(&users),
            f.file("environments/dev.env.yaml"),
            f.root.clone()
        ]
    );
    let counts = shown.map(|item| (item.requests, item.environments));
    assert_eq!(counts, [(2, 0), (0, 1), (3, 1)]);
}

#[test]
fn a_change_is_shown_before_it_is_confirmed() {
    let mut f = fixture();
    let users = f.add_folder("Users");
    f.add_request(&users, "Get");
    let list = f.add_request(&users, "List");
    f.write(
        "requests/users/get.http.yaml",
        "kind: http\nmethod: GET\nname: Get\nurl: https://a.test\n",
    );
    assert!(f.mark(folder(&users)).changes.is_empty());

    f.write(
        "requests/users/get.http.yaml",
        "kind: http\nmethod: POST\nname: Billing\nurl: https://a.test\nbody:\n  type: json\n",
    );
    f.store.delete_node(&f.id, &list).unwrap();
    f.add_request(&users, "New");

    let shown = f.pending().remove(0);
    let change = |file: &str| {
        let file = format!("requests/users/{file}");
        shown.changes.iter().find(|c| c.file == file).unwrap()
    };
    let edited = change("get.http.yaml");
    assert_eq!(edited.change, FileChange::Edited);
    assert_eq!(
        edited.details,
        [
            "body.type (added)",
            "method: GET → POST",
            "name: Get → Billing"
        ]
    );
    assert_eq!(change("list.http.yaml").change, FileChange::Removed);
    assert_eq!(change("new.http.yaml").change, FileChange::Added);

    f.store.reconfirm_removal(&shown.choice()).unwrap();
    assert!(f.pending()[0].changes.is_empty());
}

#[test]
fn a_changed_credential_is_named_but_not_kept_in_the_list() {
    let mut f = fixture();
    let path = f.add_request("", "Get");
    let with_url = |f: &Fixture, url: &str| {
        let text = format!("kind: http\nmethod: GET\nname: Get\nurl: {url}\n");
        f.write("requests/get.http.yaml", &text);
    };
    with_url(&f, "https://a.test/?api_key=Opaque-5521");
    f.mark(request(&path));
    with_url(&f, "https://b.test/?api_key=Opaque-5521");

    assert_eq!(f.pending()[0].changes[0].details, ["url"]);
    let list = fs::read_to_string(f.store.app_data().join("removals.json")).unwrap();
    assert!(!list.contains("Opaque"));
}
