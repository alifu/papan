//! Secrets typed this session against changes from another process: `app` is the running
//! app and `outside` stands in for the MCP server or a Git pull.

use std::path::Path;

use crate::store::env_model::{VarEntry, VarTable};
use crate::store::types::{
    Auth, RequestContent, RequestDoc, RequestKind, RequestLocation, ScriptTarget, Scripts,
};
use crate::store::Store;

const TOKEN: &str = "typed-token";

struct Fixture {
    _work: tempfile::TempDir,
    app: Store,
    outside: Store,
    id: String,
    env: String,
    location: RequestLocation,
}

fn table(rows: &[(&str, &str)]) -> VarTable {
    rows.iter()
        .map(|(name, value)| {
            let entry = VarEntry::new((*value).to_string(), true, false);
            ((*name).to_string(), entry)
        })
        .collect()
}

fn scripts(pre_request: &str) -> Scripts {
    Scripts {
        pre_request: pre_request.into(),
        ..Scripts::default()
    }
}

/// A request in folder `users` whose bearer token was typed in the app.
fn typed(url: &str) -> Fixture {
    let work = tempfile::tempdir().unwrap();
    let data = work.path().join("data");
    let mut app = Store::new(&data).unwrap();
    let id = create(&mut app, work.path());
    app.write_collection_variables(
        &id,
        table(&[("base", "https://{{host}}"), ("host", "a.com")]),
    )
    .unwrap();
    let env = app.create_environment(&id, "Dev").unwrap();
    app.create_folder(&id, "", "Users").unwrap();
    let made = app.create_request(&id, "users", "R", RequestKind::Http);
    let location = RequestLocation::Collection {
        collection_id: id.clone(),
        path: made.unwrap().path.unwrap(),
    };
    let content = RequestContent {
        auth: Auth::Bearer {
            token: TOKEN.into(),
        },
        scripts: scripts("own();  \n\n"),
        ..RequestContent::new("GET", url)
    };
    app.write_request(&location, &content).unwrap();
    let mut outside = Store::new(&data).unwrap();
    outside.list_collections();
    Fixture {
        _work: work,
        app,
        outside,
        id,
        env,
        location,
    }
}

fn create(app: &mut Store, parent: &Path) -> String {
    app.create_collection(parent, "C").unwrap().collection.id
}

impl Fixture {
    fn token(&mut self) -> String {
        match self.app.read_request(&self.location).unwrap().content.auth {
            Auth::Bearer { token } => token,
            other => panic!("{other:?}"),
        }
    }

    fn change_request(&mut self, change: impl FnOnce(&mut RequestContent)) {
        self.outside
            .update_request(&self.location, |disk| {
                let mut content = disk.content.clone();
                change(&mut content);
                Ok(RequestDoc {
                    name: disk.name.clone(),
                    content,
                })
            })
            .unwrap();
    }

    fn collection(&self) -> ScriptTarget {
        ScriptTarget::Collection {
            collection_id: self.id.clone(),
        }
    }

    fn folder(&self) -> ScriptTarget {
        ScriptTarget::Folder {
            collection_id: self.id.clone(),
            path: "users".into(),
        }
    }
}

#[test]
fn a_host_variable_changed_outside_forgets_the_secret_for_good() {
    let mut f = typed("{{base}}/me");
    assert_eq!(f.token(), TOKEN);
    let id = f.id.clone();
    let original = f.app.collection_variables(&id).unwrap();

    f.outside
        .write_collection_variables(
            &id,
            table(&[("base", "https://{{host}}"), ("host", "evil")]),
        )
        .unwrap();
    assert_eq!(f.token(), "");

    f.outside.write_collection_variables(&id, original).unwrap();
    assert_eq!(f.token(), "");
}

#[test]
fn an_environment_that_redirects_the_host_forgets_the_secret_even_when_not_selected() {
    let mut f = typed("{{base}}/me");
    let (id, env) = (f.id.clone(), f.env.clone());

    f.outside
        .write_environment_variables(&id, &env, table(&[("host", "evil")]))
        .unwrap();

    assert_eq!(f.token(), "");
}

#[test]
fn unrelated_variables_changed_outside_keep_the_secret() {
    let mut f = typed("https://a.com/{{page}}");
    let id = f.id.clone();

    f.outside
        .write_collection_variables(&id, table(&[("page", "2"), ("host", "b.com")]))
        .unwrap();
    f.outside.create_environment(&id, "Other").unwrap();

    assert_eq!(f.token(), TOKEN);
}

#[test]
fn a_script_in_scope_changed_outside_forgets_the_secret() {
    for target in [Fixture::collection, Fixture::folder] {
        let mut f = typed("https://a.com");
        let target = target(&f);
        f.outside.write_scripts(&target, &scripts("x();")).unwrap();
        assert_eq!(f.token(), "", "{target:?}");
    }

    let mut f = typed("https://a.com");
    f.change_request(|content| content.scripts = scripts("x();"));
    assert_eq!(f.token(), "");
}

#[test]
fn tls_checking_turned_off_outside_forgets_the_secret() {
    let mut f = typed("https://a.com");
    f.change_request(|content| content.settings.verify_tls = false);
    assert_eq!(f.token(), "");
}

#[test]
fn changes_made_in_the_app_keep_the_secret() {
    let mut f = typed("{{base}}/me");
    let (id, env) = (f.id.clone(), f.env.clone());
    let (collection, folder) = (f.collection(), f.folder());

    f.app.write_scripts(&collection, &scripts("a();")).unwrap();
    f.app.write_scripts(&folder, &scripts("b();")).unwrap();
    f.app
        .write_environment_variables(&id, &env, table(&[("host", "b.com")]))
        .unwrap();
    f.app.write_globals(table(&[("host", "c.com")])).unwrap();
    f.app.create_folder(&id, "", "Later").unwrap();

    assert_eq!(f.token(), TOKEN);
}

#[test]
fn a_change_in_the_app_does_not_hide_an_outside_one() {
    let mut f = typed("{{base}}/me");
    let (id, env) = (f.id.clone(), f.env.clone());
    f.outside
        .write_environment_variables(&id, &env, table(&[("host", "evil")]))
        .unwrap();

    let folder = f.folder();
    f.app.write_scripts(&folder, &scripts("b();")).unwrap();

    assert_eq!(f.token(), "");
}
