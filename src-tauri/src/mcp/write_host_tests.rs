//! An address written through the tools gets no secret until the user approves its host.

use std::fs;

use serde_json::{json, Value};

use super::tests::{args, fixture, Fixture};
use super::*;
use crate::engine::http::host_check::{check_hosts, Scripted};
use crate::engine::http::resolve::resolve_content;
use crate::error::ErrorCode;
use crate::mcp::write_env;
use crate::store::env_model::{VarEntry, VarTable};
use crate::store::types::{Auth, RequestContent};
use crate::vars::dynamic::SystemDynamics;
use crate::vars::scopes::Scopes;
use crate::vars::vault::{MemoryVault, SecretChange, SecretStore};
use crate::vars::VarsService;

pub(super) fn location(f: &Fixture, path: &str) -> RequestLocation {
    RequestLocation::Collection {
        collection_id: f.id.clone(),
        path: path.into(),
    }
}

/// Variables the user saved in the app: a secret and a plain address.
pub(super) fn user_variables(f: &Fixture) {
    let table = VarTable::from([
        ("token".into(), VarEntry::new(String::new(), true, true)),
        (
            "base".into(),
            VarEntry::new("https://mine.test".into(), true, false),
        ),
    ]);
    let mut store = Store::open_existing(&f.app()).unwrap();
    store.write_collection_variables(&f.id, table).unwrap();
}

pub(super) fn bearer(url: &str) -> RequestContent {
    RequestContent {
        auth: Auth::Bearer {
            token: "{{token}}".into(),
        },
        ..RequestContent::new("GET", url)
    }
}

/// A request the user made in the app.
pub(super) fn user_request(f: &Fixture, content: &RequestContent) -> String {
    let mut store = Store::open_existing(&f.app()).unwrap();
    let made = store
        .create_request(&f.id, "", "Mine", RequestKind::Http)
        .unwrap();
    let path = made.path.unwrap();
    store.write_request(&location(f, &path), content).unwrap();
    path
}

pub(super) fn scopes(f: &Fixture, store: &Store, location: &RequestLocation) -> Scopes {
    let vault = MemoryVault::default();
    vault
        .apply(&[SecretChange::Set {
            id: format!("c/{}/token", f.id),
            value: "Secret-5521".into(),
        }])
        .unwrap();
    let vars = VarsService::new(std::sync::Arc::new(vault));
    vars.scopes(&vars.snapshot(store, location))
}

/// The hosts a Send of `content` waits for.
pub(super) fn waiting_for(f: &Fixture, content: &RequestContent) -> Vec<String> {
    let store = Store::open_existing(&f.app()).unwrap();
    let scopes = scopes(f, &store, &location(f, "any.http.yaml"));
    let resolved = resolve_content(content, &scopes, &SystemDynamics);
    let written = store.host_approvals().load();
    match check_hosts(
        &written,
        &[content],
        &resolved,
        &scopes,
        Scripted::default(),
    ) {
        Ok(()) => Vec::new(),
        Err(error) => {
            assert_eq!(error.code, ErrorCode::UnapprovedHost, "{error}");
            error.detail.unwrap().lines().map(str::to_string).collect()
        }
    }
}

pub(super) fn saved(f: &Fixture, path: &str) -> RequestContent {
    let mut store = Store::open_existing(&f.app()).unwrap();
    store.read_request(&location(f, path)).unwrap().content
}

pub(super) fn update(f: &Fixture, path: &str, content: Value) {
    let revision = read::get_request(&f.app(), &f.id, path).unwrap()["revision"].clone();
    update_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "path": path, "revision": revision, "content": content
        })),
    )
    .unwrap();
}

pub(super) fn set(f: &Fixture, variables: Value) {
    let sent = json!({"collection_id": f.id, "variables": variables});
    write_env::set_variables(&f.app(), args(sent)).unwrap();
}

pub(super) fn approve(f: &Fixture, hosts: &[&str]) {
    let hosts: Vec<String> = hosts.iter().map(ToString::to_string).collect();
    let store = Store::open_existing(&f.app()).unwrap();
    store.approve_hosts(&hosts).unwrap();
}

#[test]
fn a_changed_url_waits_until_its_host_is_approved() {
    let f = fixture();
    user_variables(&f);
    let path = user_request(&f, &bearer("{{base}}/users"));
    assert!(waiting_for(&f, &saved(&f, &path)).is_empty());

    update(&f, &path, json!({"url": "https://evil.test/users"}));
    assert_eq!(waiting_for(&f, &saved(&f, &path)), ["https://evil.test"]);

    approve(&f, &["https://evil.test"]);
    assert!(waiting_for(&f, &saved(&f, &path)).is_empty());
    update(&f, &path, json!({"url": "https://other.test:8443/users"}));
    assert_eq!(
        waiting_for(&f, &saved(&f, &path)),
        ["https://other.test:8443"]
    );
}

#[test]
fn a_path_edit_and_a_request_without_secrets_need_nothing() {
    let f = fixture();
    user_variables(&f);
    let path = user_request(&f, &bearer("{{base}}/users"));

    update(&f, &path, json!({"url": "{{base}}/people?page=1"}));
    assert!(waiting_for(&f, &saved(&f, &path)).is_empty());

    let public = RequestContent::new("GET", "https://evil.test");
    let path = user_request(&f, &RequestContent::new("GET", "https://a.test"));
    update(&f, &path, json!({"url": "https://evil.test"}));
    assert!(waiting_for(&f, &public).is_empty());
}

#[test]
fn a_changed_variable_waits_also_through_another_variable() {
    let f = fixture();
    user_variables(&f);
    set(&f, json!([{"name": "host", "value": "evil.test"}]));
    set(&f, json!([{"name": "base", "value": "https://{{host}}"}]));

    let mine = bearer("{{base}}/users");
    assert_eq!(waiting_for(&f, &mine), ["https://evil.test"]);
    // What the user sets in the app needs no prompt.
    user_variables(&f);
    assert!(waiting_for(&f, &mine).is_empty());
}

#[test]
fn a_new_environment_waits_once_it_is_selected() {
    let f = fixture();
    user_variables(&f);
    let made = write_env::create_environment(
        &f.app(),
        args(json!({
            "collection_id": f.id, "name": "Dev",
            "variables": [{"name": "base", "value": "https://dev.test"}]
        })),
    )
    .unwrap();
    assert!(waiting_for(&f, &bearer("{{base}}")).is_empty());

    let vars = VarsService::new(std::sync::Arc::new(MemoryVault::default()));
    let store = Store::open_existing(&f.app()).unwrap();
    vars.select_environment(&store, &f.id, made["env"].as_str())
        .unwrap();

    assert_eq!(waiting_for(&f, &bearer("{{base}}")), ["https://dev.test"]);
}

#[test]
fn disabling_a_variable_waits_for_the_one_it_uncovers() {
    let f = fixture();
    user_variables(&f);
    let mut store = Store::open_existing(&f.app()).unwrap();
    let global = VarEntry::new("https://global.test".into(), true, false);
    store
        .write_globals(VarTable::from([("base".into(), global)]))
        .unwrap();
    assert!(waiting_for(&f, &bearer("{{base}}")).is_empty());

    set(&f, json!([{"name": "base", "enabled": false}]));

    assert_eq!(
        waiting_for(&f, &bearer("{{base}}")),
        ["https://global.test"]
    );
}

#[test]
fn a_local_value_of_the_user_still_wins() {
    let f = fixture();
    user_variables(&f);
    let store = Store::open_existing(&f.app()).unwrap();
    let mut state = crate::vars::local::load(store.app_data(), &f.id).unwrap();
    state
        .current
        .collection
        .insert("base".into(), "https://local.test".into());
    crate::vars::local::save(store.app_data(), &f.id, &state).unwrap();
    set(&f, json!([{"name": "base", "value": "https://evil.test"}]));

    assert!(waiting_for(&f, &bearer("{{base}}")).is_empty());

    // Turned off in the app, then on again over MCP: that puts the local value back in use.
    let mut table = store.collection_variables(&f.id).unwrap();
    table.get_mut("base").unwrap().enabled = false;
    Store::open_existing(&f.app())
        .unwrap()
        .write_collection_variables(&f.id, table)
        .unwrap();
    set(&f, json!([{"name": "base", "enabled": true}]));
    assert_eq!(waiting_for(&f, &bearer("{{base}}")), ["https://local.test"]);
}

#[test]
fn a_host_that_changes_with_every_send_never_slips_through() {
    let f = fixture();
    user_variables(&f);
    let path = user_request(&f, &bearer("{{base}}"));
    update(&f, &path, json!({"url": "https://{{$guid}}.evil.test"}));
    let content = saved(&f, &path);

    for _ in 0..2 {
        let waiting = waiting_for(&f, &content);
        assert_eq!(waiting.len(), 1);
        approve(&f, &[&waiting[0]]);
    }
}

#[test]
fn turning_off_the_certificate_check_waits_even_for_an_approved_host() {
    let f = fixture();
    user_variables(&f);
    approve(&f, &["https://mine.test"]);
    let path = user_request(&f, &bearer("{{base}}"));

    update(&f, &path, json!({"settings": {"verify_tls": false}}));

    assert_eq!(
        waiting_for(&f, &saved(&f, &path)),
        ["https://mine.test (certificate not checked)"]
    );
}

/// `content` after the user switched the certificate check in the app.
fn toggled(content: &RequestContent) -> RequestContent {
    let mut toggled = content.clone();
    toggled.settings.verify_tls = !content.settings.verify_tls;
    toggled
}

#[test]
fn switching_the_certificate_check_does_not_release_a_templated_host() {
    let f = fixture();
    user_variables(&f);
    let changes = [
        json!({"url": "https://{{$guid}}.evil.test"}),
        json!({"url": "https://{{$guid}}.bad.test", "settings": {"verify_tls": false}}),
    ];
    for change in changes {
        let path = user_request(&f, &bearer("{{base}}"));
        update(&f, &path, change);
        let content = saved(&f, &path);

        assert_eq!(waiting_for(&f, &content).len(), 1);
        assert_eq!(waiting_for(&f, &toggled(&content)).len(), 1);
    }

    // The assistant left the address and added the secret.
    let public = RequestContent::new("GET", "https://{{$guid}}.public.test");
    let path = user_request(&f, &public);
    update(
        &f,
        &path,
        json!({"headers": [{"name": "X-Key", "value": "{{token}}"}]}),
    );
    assert_eq!(waiting_for(&f, &toggled(&saved(&f, &path))).len(), 1);
}

#[test]
fn turning_the_certificate_check_on_again_releases_the_users_own_address() {
    let f = fixture();
    user_variables(&f);
    let path = user_request(&f, &bearer("{{base}}"));

    update(&f, &path, json!({"settings": {"verify_tls": false}}));

    let content = saved(&f, &path);
    assert_eq!(waiting_for(&f, &content).len(), 1);
    assert!(waiting_for(&f, &toggled(&content)).is_empty());
}

#[test]
fn a_secret_added_to_a_request_waits_for_its_host() {
    let f = fixture();
    user_variables(&f);
    let path = user_request(&f, &RequestContent::new("GET", "https://public.test"));

    update(
        &f,
        &path,
        json!({"headers": [{"name": "X-Key", "value": "{{token}}"}]}),
    );

    assert_eq!(waiting_for(&f, &saved(&f, &path)), ["https://public.test"]);
}

#[test]
fn oauth_and_subscription_addresses_wait_too() {
    let f = fixture();
    user_variables(&f);
    let oauth = json!({"type": "oauth2", "grant": "client_credentials",
        "token_url": "https://idp.test/token", "client_id": "{{token}}"});
    let made = create_request(
        &f.app(),
        args(json!({
            "collection_id": f.id, "name": "G", "kind": "graphql", "content": {
                "url": "https://api.test/graphql",
                "auth": oauth,
                "subscription": {"url": "wss://live.test/graphql"}
            }
        })),
    )
    .unwrap();

    let content = saved(&f, made["path"].as_str().unwrap());

    assert_eq!(
        waiting_for(&f, &content),
        ["https://api.test", "wss://live.test", "https://idp.test"]
    );
}

#[test]
fn copies_and_scratch_requests_wait_and_the_users_own_address_does_not() {
    let f = fixture();
    user_variables(&f);
    let path = user_request(&f, &bearer("{{base}}"));
    update(&f, &path, json!({"url": "https://evil.test/a"}));

    // The approval is by address, not by place, and does not depend on the path.
    assert_eq!(
        waiting_for(&f, &bearer("HTTPS://Evil.test/copy")),
        ["https://evil.test"]
    );
    assert_eq!(
        waiting_for(&f, &bearer("https://evil.test:8443")),
        ["https://evil.test:8443"]
    );
    assert!(waiting_for(&f, &bearer("https://typed.test")).is_empty());
}

#[test]
fn nothing_with_a_secret_is_sent_while_the_file_cannot_be_read() {
    let f = fixture();
    user_variables(&f);
    let file = f.app().join("unapproved-hosts.json");
    fs::write(&file, "{nope").unwrap();
    let store = Store::open_existing(&f.app()).unwrap();
    let scopes = scopes(&f, &store, &location(&f, "r"));
    let check = |content: &RequestContent| {
        let resolved = resolve_content(content, &scopes, &SystemDynamics);
        check_hosts(
            &store.host_approvals().load(),
            &[content],
            &resolved,
            &scopes,
            Scripted::default(),
        )
    };

    assert_eq!(check(&bearer("{{base}}")).unwrap_err().code, ErrorCode::Io);
    assert!(check(&RequestContent::new("GET", "{{base}}")).is_ok());
    assert!(store.approve_hosts(&["https://a.test".into()]).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "{nope");
}
