//! Refuses a variable change that would send a literal secret somewhere else. The host
//! guard of [`super::merge`] compares URLs as typed; here they are resolved first, before
//! and after the change, in every scope that the change can reach. A script can send a
//! literal anywhere, so no variable that it names may change either.

use std::collections::BTreeSet;

use super::mask;
use super::mask_detect::is_url;
use super::merge::holds_literal;
use super::restore::hides;
use crate::error::AppError;
use crate::store::collection::COLLECTION_FILE;
use crate::store::env_model::VarTable;
use crate::store::host_guard::same_hosts;
use crate::store::paths::FOLDER_FILE;
use crate::store::types::{
    Auth, NodeKind, RequestContent, RequestLocation, ScriptTarget, Scripts, TreeNode,
};
use crate::store::Store;
use crate::vars::dynamic::Dynamics;
use crate::vars::local::{self, Values};
use crate::vars::resolve::{resolve_text, Report};
use crate::vars::scopes::{Layer, Scopes, Value};
use crate::vars::types::VarSource;

/// Something that holds a literal secret and is sent to the URLs of `content`.
struct Pinned {
    name: String,
    content: RequestContent,
}

/// A script that holds a hidden value, which it may send to what a variable holds.
struct HiddenScript {
    owner: String,
    text: String,
}

#[derive(Default)]
struct Guarded {
    pinned: Vec<Pinned>,
    scripts: Vec<HiddenScript>,
}

impl Guarded {
    fn add_scripts(&mut self, owner: &str, scripts: &Scripts) {
        let phases = [&scripts.pre_request, &scripts.post_response];
        let hidden = phases.into_iter().filter(|text| hides(&mask::text(text)));
        self.scripts.extend(hidden.map(|text| HiddenScript {
            owner: owner.to_string(),
            text: text.clone(),
        }));
    }

    fn add_request(&mut self, name: &str, content: RequestContent) {
        self.add_scripts(name, &content.scripts);
        if holds_literal(&content) {
            self.pinned.push(Pinned {
                name: format!("The {name}"),
                content,
            });
        }
    }
}

/// Whether `name` stands in `script` as a whole word.
fn names(script: &str, name: &str) -> bool {
    let in_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    script.match_indices(name).any(|(at, _)| {
        !in_word(script[..at].chars().next_back())
            && !in_word(script[at + name.len()..].chars().next())
    })
}

/// The variables of one scope; `current` are the user's local values, which win.
#[derive(Clone, Copy)]
struct Scope<'a> {
    source: VarSource,
    table: &'a VarTable,
    current: Option<&'a Values>,
}

/// Dynamic values differ on each send, so only their names are compared.
struct DynamicNames;

impl Dynamics for DynamicNames {
    fn value(&self, name: &str) -> Option<String> {
        Some(format!("{{{{{name}}}}}"))
    }
}

impl Scope<'_> {
    fn layer(&self, with_current: bool) -> Layer {
        let value = |name: &String, secret: bool, shared: &String| {
            if secret {
                // Its value is unknown here, but the same name in the same scope has the same.
                return Value::secret(Some(format!("{{{{secret {:?} {name}}}}}", self.source)));
            }
            let current = self.current.filter(|_| with_current);
            Value::plain(current.and_then(|all| all.get(name)).unwrap_or(shared))
        };
        Layer {
            source: self.source,
            vars: self
                .table
                .iter()
                .filter(|(_, entry)| entry.enabled)
                .map(|(name, entry)| (name.clone(), value(name, entry.secret, &entry.value)))
                .collect(),
        }
    }
}

fn scopes(parts: &[Scope], with_current: bool) -> Scopes {
    Scopes::new(parts.iter().map(|part| part.layer(with_current)).collect())
}

/// `content` with its URLs as they are sent.
fn resolved(content: &RequestContent, scopes: &Scopes) -> RequestContent {
    let resolve = |url: &str| resolve_text(url, scopes, &DynamicNames, &mut Report::default());
    let mut sent = content.clone();
    sent.url = resolve(&sent.url);
    sent.subscription.url = resolve(&sent.subscription.url);
    if let Some(wsdl) = &mut sent.soap.wsdl {
        wsdl.url = resolve(&wsdl.url);
    }
    if let Auth::Oauth2 {
        auth_url,
        token_url,
        ..
    } = &mut sent.auth
    {
        *auth_url = resolve(auth_url);
        *token_url = resolve(token_url);
    }
    sent
}

/// Every folder, request and unreadable file of the collection, with its path.
fn nodes(store: &Store, id: &str) -> Result<Vec<(NodeKind, String)>, AppError> {
    fn collect(nodes: &[TreeNode], found: &mut Vec<(NodeKind, String)>) {
        for node in nodes {
            found.push((node.kind, node.path.clone()));
            collect(&node.children, found);
        }
    }
    let mut found = Vec::new();
    collect(&store.read_tree(id)?.children, &mut found);
    Ok(found)
}

/// The paths of the requests of the collection.
pub(super) fn request_paths(store: &Store, id: &str) -> Result<Vec<String>, AppError> {
    let requests = nodes(store, id)?.into_iter();
    Ok(requests
        .filter(|(kind, _)| *kind == NodeKind::Request)
        .map(|(_, path)| path)
        .collect())
}

fn skipped(path: &str) -> String {
    format!(
        "`{path}` cannot be read, so it was not checked. If it holds a hidden value, this \
         change could send it somewhere else once the file is repaired. Tell the user."
    )
}

/// What the collection holds that a variable change could send somewhere else. One file
/// that cannot be read must not block every change, so it is skipped with a warning.
fn guarded(store: &mut Store, id: &str, warnings: &mut Vec<String>) -> Result<Guarded, AppError> {
    let mut found = Guarded::default();
    let mut unreadable = BTreeSet::new();
    let collection_id = id.to_string();
    match store.read_scripts(&ScriptTarget::Collection { collection_id }) {
        Ok(scripts) => found.add_scripts("the collection", &scripts),
        Err(_) => {
            unreadable.insert(COLLECTION_FILE.to_string());
        }
    }
    for (kind, path) in nodes(store, id)? {
        let collection_id = id.to_string();
        match kind {
            NodeKind::Invalid => {
                unreadable.insert(path);
            }
            NodeKind::Folder => {
                let name = format!("folder `{path}`");
                let file = format!("{path}/{FOLDER_FILE}");
                match store.read_scripts(&ScriptTarget::Folder {
                    collection_id,
                    path,
                }) {
                    Ok(scripts) => found.add_scripts(&name, &scripts),
                    Err(_) => {
                        unreadable.insert(file);
                    }
                }
            }
            NodeKind::Request => {
                let name = format!("request `{path}`");
                let location = RequestLocation::Collection {
                    collection_id,
                    path: path.clone(),
                };
                match store.read_request(&location) {
                    Ok(doc) => found.add_request(&name, doc.content),
                    Err(_) => {
                        unreadable.insert(path);
                    }
                }
            }
        }
    }
    warnings.extend(unreadable.iter().map(|path| skipped(path)));
    Ok(found)
}

/// URL variables with a literal inside, such as `https://ann:<hidden>@{{host}}`.
fn pinned_variables(table: &VarTable) -> impl Iterator<Item = Pinned> + '_ {
    let is_pinned = |value: &str| is_url(value) && hides(&mask::plain(value));
    table
        .iter()
        .filter(move |(_, entry)| !entry.secret && is_pinned(&entry.value))
        .map(|(name, entry)| Pinned {
            name: format!("Variable `{name}`"),
            content: RequestContent::new("GET", &entry.value),
        })
}

/// A script reads a variable as it is or resolved, so neither may change.
fn check_scripts(
    scripts: &[HiddenScript],
    before: &Scopes,
    after: &Scopes,
) -> Result<(), AppError> {
    let value = |scopes: &Scopes, name: &str| {
        let reference = format!("{{{{{name}}}}}");
        let sent = resolve_text(&reference, scopes, &DynamicNames, &mut Report::default());
        (scopes.lookup(name).cloned(), sent)
    };
    let all: BTreeSet<&str> = before.names().into_iter().chain(after.names()).collect();
    for name in all {
        let Some(HiddenScript { owner, .. }) = scripts.iter().find(|s| names(&s.text, name)) else {
            continue;
        };
        if value(before, name) != value(after, name) {
            return Err(AppError::invalid_input(format!(
                "A script of {owner} holds a hidden value and names the variable `{name}`, \
                 which this change would alter. Change the variable in Papan."
            )));
        }
    }
    Ok(())
}

fn check(guarded: &Guarded, before: &[Scope], after: &[Scope]) -> Result<(), AppError> {
    let of_scopes: Vec<Pinned> = before
        .iter()
        .flat_map(|scope| pinned_variables(scope.table))
        .collect();
    // What the user sends now, and what everyone without local values sends.
    for with_current in [true, false] {
        let (before, after) = (scopes(before, with_current), scopes(after, with_current));
        check_scripts(&guarded.scripts, &before, &after)?;
        let moved = guarded.pinned.iter().chain(&of_scopes).find(|pinned| {
            let content = &pinned.content;
            !same_hosts(&resolved(content, &before), &resolved(content, &after))
        });
        if let Some(Pinned { name, .. }) = moved {
            return Err(AppError::invalid_input(format!(
                "{name} holds a hidden value, and this change would send it to another scheme, \
                 host or port. Change the variable in Papan."
            )));
        }
    }
    Ok(())
}

/// Checks `new` as the collection's own variables, with each environment and without one.
pub(super) fn check_collection(
    store: &mut Store,
    id: &str,
    new: &VarTable,
    warnings: &mut Vec<String>,
) -> Result<(), AppError> {
    let guarded = guarded(store, id, warnings)?;
    let globals = store.globals()?.variables;
    let old = store.collection_variables(id)?;
    let local = local::load(store.app_data(), id)?.current;
    let global = Scope {
        source: VarSource::Global,
        table: &globals,
        current: None,
    };
    let collection = |table| Scope {
        source: VarSource::Collection,
        table,
        current: Some(&local.collection),
    };
    check(
        &guarded,
        &[global, collection(&old)],
        &[global, collection(new)],
    )?;
    let environments = store.environments(id)?;
    for summary in environments.iter().filter(|summary| !summary.invalid) {
        let table = store.read_environment(id, &summary.env)?.variables;
        let environment = Scope {
            source: VarSource::Environment,
            table: &table,
            current: local.environments.get(&summary.env),
        };
        check(
            &guarded,
            &[global, collection(&old), environment],
            &[global, collection(new), environment],
        )?;
    }
    Ok(())
}

/// Checks `new` as the variables of `env`. A new environment (`None`) is compared with
/// what is sent without one: otherwise creating it would go around the check.
pub(super) fn check_environment(
    store: &mut Store,
    id: &str,
    env: Option<&str>,
    new: &VarTable,
    warnings: &mut Vec<String>,
) -> Result<(), AppError> {
    let guarded = guarded(store, id, warnings)?;
    let globals = store.globals()?.variables;
    let collection = store.collection_variables(id)?;
    let local = local::load(store.app_data(), id)?.current;
    let old = match env {
        Some(env) => store.read_environment(id, env)?.variables,
        None => VarTable::new(),
    };
    let lower = [
        Scope {
            source: VarSource::Global,
            table: &globals,
            current: None,
        },
        Scope {
            source: VarSource::Collection,
            table: &collection,
            current: Some(&local.collection),
        },
    ];
    let environment = |table| Scope {
        source: VarSource::Environment,
        table,
        current: env.and_then(|env| local.environments.get(env)),
    };
    check(
        &guarded,
        &[lower[0], lower[1], environment(&old)],
        &[lower[0], lower[1], environment(new)],
    )
}
