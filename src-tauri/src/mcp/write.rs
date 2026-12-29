//! The create and update tools (plan 14b). Each holds the store lock from its checks to
//! its write, and no result carries a value that the read tools would hide.

use std::path::{Path, PathBuf};

use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use super::patch::{ContentPatch, ScriptsPatch};
use super::{add_only, mask, merge, read, write_scripts};
use crate::error::AppError;
use crate::store::collection::COLLECTION_FILE;
use crate::store::fsio::{self, EntryKind};
use crate::store::types::{
    RequestDoc, RequestKind, RequestLocation, ScriptTarget, Scripts, TreeNode,
};
use crate::store::Store;

const UNAPPROVED_WARNING: &str =
    "New or changed scripts do not run until the user reviews and approves them in Papan. Tell the user.";
const UNTRUSTED_WARNING: &str =
    "Scripts were saved but do not run until the user trusts this collection in Papan.";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateCollectionArgs {
    name: String,
    /// Absolute path of an existing folder; the collection becomes a new folder in it.
    parent_folder: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCollectionArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    name: Option<String>,
    scripts: Option<ScriptsPatch>,
    /// `revision` from `get_scripts`; required with `scripts`.
    revision: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateFolderArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// A folder's `path`; the collection root when absent.
    #[serde(default)]
    parent: String,
    name: String,
    scripts: Option<ScriptsPatch>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateFolderArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// A folder node's `path` from `list_collections`.
    path: String,
    name: Option<String>,
    scripts: Option<ScriptsPatch>,
    /// `revision` from `get_scripts`; required with `scripts`.
    revision: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateRequestArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// A folder's `path`; the collection root when absent.
    #[serde(default)]
    parent: String,
    name: String,
    /// `http`, `graphql`, `soap`, `ws` or `grpc`.
    #[schemars(with = "String")]
    kind: RequestKind,
    content: Option<ContentPatch>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateRequestArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// A request node's `path` from `list_collections`.
    path: String,
    /// `revision` from `get_request`.
    revision: String,
    name: Option<String>,
    content: Option<ContentPatch>,
}

/// The canonical form of `parent`, if a new collection may be made in it.
fn parent_folder(app_data: &Path, parent: &str) -> Result<PathBuf, AppError> {
    let parent = Path::new(parent);
    let refused = |reason: &str| Err(AppError::invalid_input(format!("`parent_folder` {reason}")));
    if !parent.is_absolute() {
        return refused("must be an absolute path.");
    }
    if !parent.is_dir() {
        return refused("must be a folder that exists.");
    }
    let parent = fsio::canonicalize(parent)?;
    if parent.starts_with(fsio::canonicalize(app_data)?) {
        return refused("cannot be inside Papan's app data.");
    }
    let in_collection = parent
        .ancestors()
        .any(|dir| fsio::entry_kind(&dir.join(COLLECTION_FILE)) == Some(EntryKind::File));
    if in_collection {
        return refused("cannot be inside another Papan collection.");
    }
    Ok(parent)
}

/// Refuses a name already used in `parent`, so that a retried call adds no duplicate.
fn ensure_new_name(store: &Store, id: &str, parent: &str, name: &str) -> Result<(), AppError> {
    fn children<'a>(nodes: &'a [TreeNode], path: &str) -> Option<&'a [TreeNode]> {
        if path.is_empty() {
            return Some(nodes);
        }
        nodes.iter().find_map(|node| {
            if node.path == path {
                Some(node.children.as_slice())
            } else {
                children(&node.children, path)
            }
        })
    }
    let tree = store.read_tree(id)?;
    let wanted = name.trim().to_lowercase();
    // A missing parent is reported by the create itself.
    let taken = children(&tree.children, parent)
        .unwrap_or_default()
        .iter()
        .find(|node| node.name.to_lowercase() == wanted);
    match taken {
        Some(node) => Err(AppError::invalid_input(format!(
            "That name is already used there, by the item at path `{}`.",
            node.path
        ))),
        None => Ok(()),
    }
}

pub fn create_collection(app_data: &Path, args: CreateCollectionArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let parent = parent_folder(app_data, &args.parent_folder)?;
    let wanted = args.name.trim().to_lowercase();
    for id in store.collection_ids() {
        let open = store.read_tree(&id)?.collection;
        let same_parent = Path::new(&open.path).parent() == Some(parent.as_path());
        if same_parent && open.name.to_lowercase() == wanted {
            return Err(AppError::invalid_input(format!(
                "A collection with that name already exists there: collection_id `{}` at {}.",
                open.id, open.path
            )));
        }
    }
    let made = store.create_collection(&parent, &args.name)?.collection;
    Ok(json!({ "collection_id": made.id, "path": made.path, "warnings": [] }))
}

/// The result of a folder or collection write; `revision` only when scripts were sent.
fn scripted(
    mut result: Value,
    store: &Store,
    target: &ScriptTarget,
    sent: Option<&ScriptsPatch>,
    mut warnings: Vec<String>,
) -> Result<Value, AppError> {
    if let Some(sent) = sent {
        result["revision"] = json!(mask::scripts_revision(&store.read_scripts(target)?));
        let id = match target {
            ScriptTarget::Collection { collection_id }
            | ScriptTarget::Folder { collection_id, .. } => collection_id,
        };
        warn_scripts(store, id, Some(sent), &mut warnings);
    }
    result["warnings"] = json!(warnings);
    Ok(result)
}

pub fn update_collection(app_data: &Path, args: UpdateCollectionArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = args.collection_id;
    store.ensure_changeable(&id, "change the collection")?;
    add_only::check_new_scripts(&mut store, args.scripts.as_ref())?;
    let mut warnings = Vec::new();
    store.update_collection_file(&id, args.name.as_deref(), |disk| {
        let sent = args.scripts.as_ref();
        write_scripts::updated(disk, sent, args.revision.as_deref(), &mut warnings)
    })?;
    let result = json!({ "collection_id": id });
    let target = ScriptTarget::Collection { collection_id: id };
    scripted(result, &store, &target, args.scripts.as_ref(), warnings)
}

pub fn create_folder(app_data: &Path, args: CreateFolderArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = args.collection_id;
    ensure_new_name(&store, &id, &args.parent, &args.name)?;
    add_only::check_new_scripts(&mut store, args.scripts.as_ref())?;
    let mut warnings = Vec::new();
    let scripts = match &args.scripts {
        Some(sent) => write_scripts::merged(&Scripts::default(), sent, &mut warnings)?,
        None => Scripts::default(),
    };
    let path = store.create_scripted_folder(&id, &args.parent, &args.name, &scripts)?;
    let result = json!({ "path": path });
    let target = ScriptTarget::Folder {
        collection_id: id,
        path,
    };
    scripted(result, &store, &target, args.scripts.as_ref(), warnings)
}

pub fn update_folder(app_data: &Path, args: UpdateFolderArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = args.collection_id;
    store.ensure_changeable(&id, "change a folder")?;
    add_only::check_new_scripts(&mut store, args.scripts.as_ref())?;
    let mut warnings = Vec::new();
    store.update_folder_file(&id, &args.path, args.name.as_deref(), |disk| {
        let sent = args.scripts.as_ref();
        write_scripts::updated(disk, sent, args.revision.as_deref(), &mut warnings)
    })?;
    let result = json!({ "path": args.path });
    let target = ScriptTarget::Folder {
        collection_id: id,
        path: args.path,
    };
    scripted(result, &store, &target, args.scripts.as_ref(), warnings)
}

fn warn_scripts(store: &Store, id: &str, sent: Option<&ScriptsPatch>, warnings: &mut Vec<String>) {
    let sends_code = sent.is_some_and(|scripts| {
        [&scripts.pre_request, &scripts.post_response]
            .into_iter()
            .flatten()
            .any(|code| !code.is_empty())
    });
    if !sends_code {
        return;
    }
    warnings.push(UNAPPROVED_WARNING.to_string());
    if !store.scripts_trusted(id) {
        warnings.push(UNTRUSTED_WARNING.to_string());
    }
}

/// The result of a request write, with the revision of what the file now holds.
fn written(app_data: &Path, id: &str, path: &str, warnings: &[String]) -> Result<Value, AppError> {
    let revision = read::get_request(app_data, id, path)?["revision"].clone();
    Ok(json!({ "path": path, "revision": revision, "warnings": warnings }))
}

pub fn create_request(app_data: &Path, args: CreateRequestArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = &args.collection_id;
    ensure_new_name(&store, id, &args.parent, &args.name)?;
    let patch = args.content.unwrap_or_default();
    add_only::check_new_scripts(&mut store, patch.scripts.as_ref())?;
    let mut warnings = Vec::new();
    let path = store.add_built_request(id, &args.parent, &args.name, args.kind, |starter| {
        let merged = merge::merge(starter, &patch)?;
        warnings = merged.warnings;
        Ok(merged.content)
    })?;
    warn_scripts(&store, id, patch.scripts.as_ref(), &mut warnings);
    written(app_data, id, &path, &warnings)
}

pub fn update_request(app_data: &Path, args: UpdateRequestArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = &args.collection_id;
    store.ensure_changeable(id, "change a request")?;
    let patch = args.content.unwrap_or_default();
    add_only::check_new_scripts(&mut store, patch.scripts.as_ref())?;
    let location = RequestLocation::Collection {
        collection_id: id.clone(),
        path: args.path.clone(),
    };
    let mut warnings = Vec::new();
    store.update_request(&location, |disk| {
        let merged = merge::update(&disk.content, &args.revision, &patch)?;
        warnings = merged.warnings;
        Ok(RequestDoc {
            name: args.name.clone().unwrap_or_else(|| disk.name.clone()),
            content: merged.content,
        })
    })?;
    warn_scripts(&store, id, patch.scripts.as_ref(), &mut warnings);
    written(app_data, id, &args.path, &warnings)
}

#[cfg(test)]
#[path = "write_tests.rs"]
pub(in crate::mcp) mod tests;

#[cfg(test)]
#[path = "write_env_tests.rs"]
mod env_tests;

#[cfg(test)]
#[path = "write_scripts_tests.rs"]
mod scripts_tests;

#[cfg(test)]
#[path = "var_guard_tests.rs"]
mod guard_tests;

#[cfg(test)]
#[path = "write_approval_tests.rs"]
mod approval_tests;

#[cfg(test)]
#[path = "write_kinds_tests.rs"]
mod kinds_tests;

#[cfg(test)]
#[path = "write_grpc_tests.rs"]
mod grpc_tests;

#[cfg(test)]
#[path = "write_protos_tests.rs"]
mod protos_tests;

#[cfg(test)]
#[path = "write_host_tests.rs"]
mod host_tests;

#[cfg(test)]
#[path = "write_host_leak_tests.rs"]
mod host_leak_tests;

#[cfg(test)]
#[path = "write_host_script_tests.rs"]
mod host_script_tests;

#[cfg(test)]
#[path = "add_only_tests.rs"]
mod add_only_tests;
