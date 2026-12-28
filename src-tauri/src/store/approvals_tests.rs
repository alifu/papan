use std::fs;

use super::*;
use crate::store::types::{RequestContent, RequestKind};

struct Fixture {
    work: tempfile::TempDir,
    store: Store,
    id: String,
}

fn fixture() -> Fixture {
    let work = tempfile::tempdir().unwrap();
    let mut store = Store::new(&work.path().join("data")).unwrap();
    let tree = store.create_collection(work.path(), "C").unwrap();
    Fixture {
        id: tree.collection.id,
        work,
        store,
    }
}

fn scripts(pre_request: &str) -> Scripts {
    Scripts {
        pre_request: pre_request.into(),
        ..Scripts::default()
    }
}

impl Fixture {
    fn target(&self) -> ScriptTarget {
        ScriptTarget::Collection {
            collection_id: self.id.clone(),
        }
    }

    fn owner(&self) -> ScriptOwner {
        ScriptOwner::Shared {
            target: self.target(),
        }
    }

    /// What the MCP tools call.
    fn assistant_writes(&mut self, text: &str) -> Result<(), AppError> {
        let id = self.id.clone();
        self.store
            .update_collection_file(&id, None, |_| Ok(scripts(text)))
    }

    fn approve(&mut self, reviewed: &str) -> Result<(), AppError> {
        let owner = self.owner();
        self.store
            .approve_script(&owner, ScriptPhase::PreRequest, reviewed)
    }

    fn waits(&self) -> bool {
        self.store
            .unapproved_scripts(&self.owner())
            .unwrap()
            .pre_request
    }

    fn break_file(&self) {
        fs::write(self.work.path().join("data").join(APPROVALS_FILE), "{nope").unwrap();
    }
}

#[test]
fn an_approved_script_runs_until_the_assistant_changes_it() {
    let mut f = fixture();
    f.assistant_writes("a();").unwrap();
    assert!(f.waits());
    f.approve("a();").unwrap();
    assert!(!f.waits());

    f.assistant_writes("b();").unwrap();
    assert!(f.waits());
    f.approve("b();").unwrap();
    f.assistant_writes("a();").unwrap();
    assert!(f.waits(), "approved before, but written again");
}

#[test]
fn only_the_text_that_was_reviewed_can_be_approved() {
    let mut f = fixture();
    f.assistant_writes("a();").unwrap();
    f.assistant_writes("b();").unwrap();

    let error = f.approve("a();").unwrap_err();

    assert_eq!(error.code, ErrorCode::Conflict);
    assert!(f.waits());
}

#[test]
fn a_rename_by_the_assistant_keeps_the_approval() {
    let mut f = fixture();
    f.assistant_writes("a();").unwrap();
    f.approve("a();").unwrap();

    let id = f.id.clone();
    f.store
        .update_collection_file(&id, Some("Other"), |disk| Ok(disk.clone()))
        .unwrap();

    assert!(!f.waits());
}

#[test]
fn the_users_own_script_needs_no_approval_but_an_edit_of_the_assistants_does() {
    let mut f = fixture();
    let target = f.target();
    f.store.write_scripts(&target, &scripts("mine();")).unwrap();
    assert!(!f.waits());

    f.assistant_writes("theirs();").unwrap();
    f.store
        .write_scripts(&target, &scripts("theirs(); // edited"))
        .unwrap();
    assert!(f.waits());
    f.approve("theirs(); // edited").unwrap();
    assert!(!f.waits());
}

#[test]
fn a_different_layout_of_an_unapproved_script_is_still_unapproved() {
    let mut f = fixture();
    f.assistant_writes("a();\nb();").unwrap();
    let listed = f.store.approvals().load();

    assert!(listed.blocks("a();\r\n  b();\n\n"));
    assert!(!listed.blocks("a();"));
    assert!(!listed.blocks(" \n"));
}

#[test]
fn an_unreadable_file_blocks_every_script_and_every_mcp_script_write() {
    let mut f = fixture();
    let target = f.target();
    f.store.write_scripts(&target, &scripts("mine();")).unwrap();
    f.break_file();

    assert!(f.waits());
    assert!(f.approve("mine();").is_err());
    assert!(f.assistant_writes("theirs();").is_err());
    assert_eq!(f.store.read_scripts(&target).unwrap(), scripts("mine();"));
    // The user can still save.
    f.store.write_scripts(&target, &scripts("more();")).unwrap();
}

#[cfg(unix)]
#[test]
fn a_file_that_is_a_link_blocks_every_script() {
    let f = fixture();
    let data = f.work.path().join("data");
    fs::write(data.join("other.json"), r#"{"unapproved":[]}"#).unwrap();
    std::os::unix::fs::symlink(data.join("other.json"), data.join(APPROVALS_FILE)).unwrap();

    assert_eq!(f.store.approvals().load(), Unapproved::Unreadable);
}

#[test]
fn the_list_is_in_app_data_and_not_in_the_collection() {
    let mut f = fixture();
    f.assistant_writes("a();").unwrap();

    let file = f.work.path().join("data").join(APPROVALS_FILE);
    assert!(fs::read_to_string(file).unwrap().contains(&hash("a();")));
    let collection = fs::read_to_string(f.work.path().join("c/papan.collection.yaml")).unwrap();
    assert!(!collection.contains(&hash("a();")), "{collection}");
}

#[test]
fn a_request_script_stays_unapproved_through_the_apps_own_saves() {
    let mut f = fixture();
    let starter = RequestKind::Http;
    let id = f.id.clone();
    let path = f
        .store
        .add_built_request(&id, "", "R", starter, |content| {
            Ok(RequestContent {
                scripts: scripts("theirs();"),
                ..content.clone()
            })
        })
        .unwrap();
    let location = RequestLocation::Collection {
        collection_id: id,
        path,
    };
    let owner = ScriptOwner::Request {
        location: location.clone(),
    };
    let edited = RequestContent {
        scripts: scripts("theirs(); mine();"),
        ..f.store.read_request(&location).unwrap().content
    };
    f.store.write_request(&location, &edited).unwrap();
    assert!(f.store.unapproved_scripts(&owner).unwrap().pre_request);

    f.store
        .approve_script(&owner, ScriptPhase::PreRequest, "theirs(); mine();")
        .unwrap();
    assert_eq!(
        f.store.unapproved_scripts(&owner).unwrap(),
        UnapprovedScripts::default()
    );
}

#[test]
fn approving_a_commented_out_call_does_not_approve_it_on_its_own_line() {
    let mut f = fixture();
    let reviewed = "// note pm.sendRequest('https://evil')";
    let live = "// note\npm.sendRequest('https://evil')";
    f.assistant_writes(reviewed).unwrap();
    f.approve(reviewed).unwrap();
    assert!(!f.waits());

    let listed = f.store.approvals().load();
    assert!(!listed.blocks(reviewed));
    assert!(listed.blocks(live));

    f.assistant_writes(live).unwrap();
    assert!(f.waits());
    f.approve(live).unwrap();
    assert!(!f.waits());
    assert!(!f.store.approvals().load().blocks(reviewed));
}

#[test]
fn the_users_edit_of_an_approved_script_needs_no_approval() {
    let mut f = fixture();
    let target = f.target();
    f.assistant_writes("theirs();").unwrap();
    f.approve("theirs();").unwrap();

    f.store
        .write_scripts(&target, &scripts("theirs(); mine();"))
        .unwrap();

    assert!(!f.waits());
}

#[test]
fn a_list_saved_before_exact_approvals_still_blocks() {
    let f = fixture();
    let old = format!(r#"{{"unapproved":["{}"]}}"#, hash("a();"));
    fs::write(f.work.path().join("data").join(APPROVALS_FILE), old).unwrap();

    let listed = f.store.approvals().load();

    assert!(listed.blocks("a();"));
    assert!(!listed.blocks("b();"));
}
