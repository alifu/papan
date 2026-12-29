//! What a write tool must not do while a collection is add-only, beyond the plain "no
//! updates": shadowing a variable, or stopping an existing script by listing its twin.
//! Call these with the store lock held.

use crate::error::AppError;
use crate::journey::disk as journeys;
use crate::store::add_only::refusal;
use crate::store::approvals::same_script;
use crate::store::env_model::VarTable;
use crate::store::types::{NodeKind, RequestLocation, ScriptTarget, Scripts, TreeNode};
use crate::store::Store;
use crate::vars::local;

use super::patch::ScriptsPatch;

/// Refuses a name that `env`, or the collection when `None`, already holds, and one that
/// would override or be overridden by a variable of another scope.
pub(super) fn check_new_variables<'a>(
    store: &Store,
    id: &str,
    env: Option<&str>,
    names: impl Iterator<Item = &'a String>,
) -> Result<(), AppError> {
    if !store.is_add_only(id) {
        return Ok(());
    }
    let mut taken: Vec<VarTable> =
        vec![store.globals()?.variables, store.collection_variables(id)?];
    match env {
        Some(env) => taken.push(store.read_environment(id, env)?.variables),
        None => {
            for info in store.environments(id)? {
                taken.push(store.read_environment(id, &info.env)?.variables);
            }
        }
    }
    for name in names {
        if taken.iter().any(|table| table.contains_key(name)) {
            return Err(refusal(&format!(
                "change `{name}` or add a variable that shadows it"
            )));
        }
    }
    Ok(())
}

/// Papan may still have a deleted environment selected. A new one that takes its place
/// would change what existing requests send.
pub(super) fn check_new_environment(store: &Store, id: &str, name: &str) -> Result<(), AppError> {
    if !store.is_add_only(id) {
        return Ok(());
    }
    let selected = local::load(store.app_data(), id)?.selected_env;
    if selected == Some(store.collection(id)?.new_env_stem(name)?) {
        return Err(refusal(
            "create an environment that Papan would select at once (use another name)",
        ));
    }
    Ok(())
}

fn scripts_of(
    store: &mut Store,
    id: &str,
    nodes: &[TreeNode],
    found: &mut Vec<Scripts>,
) -> Result<(), AppError> {
    for node in nodes {
        match node.kind {
            NodeKind::Folder => {
                found.push(store.read_scripts(&ScriptTarget::Folder {
                    collection_id: id.to_string(),
                    path: node.path.clone(),
                })?);
                scripts_of(store, id, &node.children, found)?;
            }
            NodeKind::Request => {
                let location = RequestLocation::Collection {
                    collection_id: id.to_string(),
                    path: node.path.clone(),
                };
                found.push(store.read_request(&location)?.content.scripts);
            }
            NodeKind::Invalid => {}
        }
    }
    Ok(())
}

/// The scripts of the journeys that can run.
fn journey_scripts(store: &Store, id: &str) -> Result<Vec<Scripts>, AppError> {
    let root = store.collection_root(id)?;
    let usable = journeys::list(&root)
        .into_iter()
        .filter(|journey| journey.error.is_none());
    let mut found = Vec::new();
    for journey in usable {
        let nodes = journeys::read(&root, &journey.file)?.nodes;
        found.extend(nodes.into_iter().map(|node| Scripts {
            pre_request: node.script,
            ..Scripts::default()
        }));
    }
    Ok(found)
}

/// Scripts are approved by their text, wherever they are. So a new script with the text of
/// a running one in an add-only collection would stop that one: refused.
pub(super) fn check_new_scripts(
    store: &mut Store,
    sent: Option<&ScriptsPatch>,
) -> Result<(), AppError> {
    let Some(sent) = sent else {
        return Ok(());
    };
    let new: Vec<&String> = [&sent.pre_request, &sent.post_response]
        .into_iter()
        .flatten()
        .filter(|code| !code.trim().is_empty())
        .collect();
    if new.is_empty() {
        return Ok(());
    }
    let mut existing = Vec::new();
    for id in store.collection_ids() {
        if !store.is_add_only(&id) {
            continue;
        }
        let tree = store.read_tree(&id)?;
        if !tree.collection.available {
            continue;
        }
        existing.push(store.read_scripts(&ScriptTarget::Collection {
            collection_id: id.clone(),
        })?);
        scripts_of(store, &id, &tree.children, &mut existing)?;
        existing.extend(journey_scripts(store, &id)?);
    }
    let approvals = store.approvals().load();
    let stops_one = existing
        .iter()
        .flat_map(|scripts| [&scripts.pre_request, &scripts.post_response])
        .filter(|code| !code.trim().is_empty() && !approvals.blocks(code))
        .any(|code| new.iter().any(|new| same_script(new, code)));
    if stops_one {
        return Err(refusal(
            "add a script with the same text as an existing one, which would stop that one \
             from running until it is approved again (leave the script out)",
        ));
    }
    Ok(())
}
