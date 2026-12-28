//! Tauri commands for collections and scratch requests. Thin adapters: lock, call the
//! plain-Rust `Store`, log failures. Watchers start on list/open/create and stop on close.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_specta::Event;

use super::approvals::{ScriptOwner, UnapprovedScripts};
use super::types::{
    CollectionChanged, CollectionTree, CollectionsChanged, RemovalsChanged, RequestContent,
    RequestDoc, RequestKind, RequestLocation, ScratchItem, ScriptTarget, Scripts, TreeChange,
};
use super::{model, watcher, Store, StoreState};
use crate::engine::http::types::HistoryEntry;
use crate::engine::http::HttpEngine;
use crate::error::AppError;
use crate::script::ScriptPhase;

type StoreResult<T> = Result<T, AppError>;

fn logged<T>(result: StoreResult<T>) -> StoreResult<T> {
    if let Err(error) = &result {
        tracing::warn!(code = ?error.code, detail = ?error.detail, "{error}");
    }
    result
}

fn with_store<T>(
    state: &StoreState,
    operation: impl FnOnce(&mut Store) -> StoreResult<T>,
) -> StoreResult<T> {
    logged(operation(&mut state.lock_store()))
}

/// Starts a watcher for every watchable collection that has none yet.
fn sync_watchers(state: &StoreState, app: &AppHandle) {
    let targets = state.lock_store().watch_targets();
    let mut watchers = state.lock_watchers();
    for (id, root) in targets {
        if watchers.contains_key(&id) {
            continue;
        }
        let emitter = app.clone();
        let on_change = move |collection_id: &str| {
            let event = CollectionChanged {
                collection_id: collection_id.to_string(),
            };
            if let Err(error) = event.emit(&emitter) {
                tracing::warn!(%error, "could not emit collectionChanged");
            }
        };
        match watcher::watch(&root, id.clone(), state.store.clone(), on_change) {
            Ok(handle) => {
                watchers.insert(id, handle);
            }
            Err(error) => tracing::warn!(detail = ?error.detail, "{error}"),
        }
    }
}

/// Tells the frontend when another process adds a collection; it then lists them again,
/// which starts the new watchers. `None` (logged) leaves the app usable without it.
pub fn watch_registry(app: &AppHandle) -> Option<watcher::CollectionWatcher> {
    let state = app.state::<StoreState>();
    let app_data = state.lock_store().app_data().to_path_buf();
    let emitter = app.clone();
    let on_change = move || {
        if let Err(error) = (CollectionsChanged {}).emit(&emitter) {
            tracing::warn!(%error, "could not emit collectionsChanged");
        }
    };
    let emitter = app.clone();
    let on_removals = move || {
        if let Err(error) = (RemovalsChanged {}).emit(&emitter) {
            tracing::warn!(%error, "could not emit removalsChanged");
        }
    };
    watcher::watch_registry(&app_data, state.store.clone(), on_change, on_removals)
        .map_err(|error| tracing::warn!(detail = ?error.detail, "{error}"))
        .ok()
}

/// Shows the native folder picker; `None` when the user cancels.
fn pick_folder(app: &AppHandle) -> StoreResult<Option<PathBuf>> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .map(|picked| {
            picked.into_path().map_err(|source| {
                AppError::invalid_input("That folder cannot be used.")
                    .with_detail(source.to_string())
            })
        })
        .transpose()
}

#[tauri::command]
#[specta::specta]
pub fn list_collections(
    state: State<'_, StoreState>,
    app: AppHandle,
) -> StoreResult<Vec<CollectionTree>> {
    let trees = with_store(&state, |store| Ok(store.list_collections()))?;
    sync_watchers(&state, &app);
    Ok(trees)
}

#[tauri::command]
#[specta::specta]
pub async fn create_collection(
    state: State<'_, StoreState>,
    app: AppHandle,
    name: String,
) -> StoreResult<Option<CollectionTree>> {
    logged(model::clean_name(&name))?;
    let Some(parent) = logged(pick_folder(&app))? else {
        return Ok(None);
    };
    let tree = with_store(&state, |store| store.create_collection(&parent, &name))?;
    sync_watchers(&state, &app);
    Ok(Some(tree))
}

#[tauri::command]
#[specta::specta]
pub async fn open_collection(
    state: State<'_, StoreState>,
    app: AppHandle,
) -> StoreResult<Option<CollectionTree>> {
    let Some(folder) = logged(pick_folder(&app))? else {
        return Ok(None);
    };
    let tree = with_store(&state, |store| store.open_collection(&folder))?;
    sync_watchers(&state, &app);
    Ok(Some(tree))
}

#[tauri::command]
#[specta::specta]
pub fn close_collection(state: State<'_, StoreState>, collection_id: String) -> StoreResult<()> {
    with_store(&state, |store| store.close_collection(&collection_id))?;
    // Dropped after the store lock is released: the watcher's callback takes that lock.
    let stopped = state.lock_watchers().remove(&collection_id);
    drop(stopped);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn read_tree(
    state: State<'_, StoreState>,
    collection_id: String,
) -> StoreResult<CollectionTree> {
    with_store(&state, |store| store.read_tree(&collection_id))
}

#[tauri::command]
#[specta::specta]
pub fn create_folder(
    state: State<'_, StoreState>,
    collection_id: String,
    parent: String,
    name: String,
) -> StoreResult<TreeChange> {
    with_store(&state, |store| {
        store.create_folder(&collection_id, &parent, &name)
    })
}

#[tauri::command]
#[specta::specta]
pub fn create_request(
    state: State<'_, StoreState>,
    collection_id: String,
    parent: String,
    name: String,
    kind: RequestKind,
) -> StoreResult<TreeChange> {
    with_store(&state, |store| {
        store.create_request(&collection_id, &parent, &name, kind)
    })
}

#[tauri::command]
#[specta::specta]
pub fn rename_node(
    state: State<'_, StoreState>,
    collection_id: String,
    path: String,
    name: String,
) -> StoreResult<TreeChange> {
    with_store(&state, |store| {
        store.rename_node(&collection_id, &path, &name)
    })
}

#[tauri::command]
#[specta::specta]
pub fn delete_node(
    state: State<'_, StoreState>,
    collection_id: String,
    path: String,
) -> StoreResult<TreeChange> {
    with_store(&state, |store| store.delete_node(&collection_id, &path))
}

#[tauri::command]
#[specta::specta]
pub fn move_node(
    state: State<'_, StoreState>,
    collection_id: String,
    path: String,
    target_folder: String,
    index: u32,
) -> StoreResult<TreeChange> {
    with_store(&state, |store| {
        store.move_node(&collection_id, &path, &target_folder, index)
    })
}

#[tauri::command]
#[specta::specta]
pub fn read_request(
    state: State<'_, StoreState>,
    location: RequestLocation,
) -> StoreResult<RequestDoc> {
    with_store(&state, |store| store.read_request(&location))
}

#[tauri::command]
#[specta::specta]
pub fn write_request(
    state: State<'_, StoreState>,
    location: RequestLocation,
    content: RequestContent,
    expected: Option<RequestContent>,
) -> StoreResult<()> {
    with_store(&state, |store| {
        store.write_request_if(&location, &content, expected.as_ref())
    })
}

/// Folder or collection scripts (plan 05 §5); request scripts travel in `RequestContent`.
#[tauri::command]
#[specta::specta]
pub fn read_scripts(state: State<'_, StoreState>, target: ScriptTarget) -> StoreResult<Scripts> {
    with_store(&state, |store| store.read_scripts(&target))
}

/// The user's decision to let a collection's scripts run (or stop them again).
#[tauri::command]
#[specta::specta]
pub fn set_scripts_trusted(
    state: State<'_, StoreState>,
    collection_id: String,
    trusted: bool,
) -> StoreResult<()> {
    with_store(&state, |store| {
        store.set_scripts_trusted(&collection_id, trusted)
    })
}

/// The user's switch for what an AI assistant may do in a collection.
#[tauri::command]
#[specta::specta]
pub fn set_add_only(
    state: State<'_, StoreState>,
    collection_id: String,
    add_only: bool,
) -> StoreResult<()> {
    with_store(&state, |store| store.set_add_only(&collection_id, add_only))
}

#[tauri::command]
#[specta::specta]
pub fn write_scripts(
    state: State<'_, StoreState>,
    target: ScriptTarget,
    scripts: Scripts,
    expected: Option<Scripts>,
) -> StoreResult<()> {
    with_store(&state, |store| {
        store.write_scripts_if(&target, &scripts, expected.as_ref())
    })
}

/// Which saved scripts of `owner` an AI assistant wrote and the user has not approved.
#[tauri::command]
#[specta::specta]
pub fn unapproved_scripts(
    state: State<'_, StoreState>,
    owner: ScriptOwner,
) -> StoreResult<UnapprovedScripts> {
    with_store(&state, |store| store.unapproved_scripts(&owner))
}

/// The user's decision to let one script run; `reviewed` is the text shown to them.
#[tauri::command]
#[specta::specta]
pub fn approve_script(
    state: State<'_, StoreState>,
    owner: ScriptOwner,
    phase: ScriptPhase,
    reviewed: String,
) -> StoreResult<()> {
    with_store(&state, |store| {
        store.approve_script(&owner, phase, &reviewed)
    })
}

/// The user's decision to let requests with secrets go to `hosts`, as shown to them.
#[tauri::command]
#[specta::specta]
pub fn approve_hosts(state: State<'_, StoreState>, hosts: Vec<String>) -> StoreResult<()> {
    with_store(&state, |store| store.approve_hosts(&hosts))
}

#[tauri::command]
#[specta::specta]
pub fn list_scratch(state: State<'_, StoreState>) -> StoreResult<Vec<ScratchItem>> {
    with_store(&state, |store| store.list_scratch())
}

#[tauri::command]
#[specta::specta]
pub fn create_scratch(state: State<'_, StoreState>, kind: RequestKind) -> StoreResult<ScratchItem> {
    with_store(&state, |store| store.create_scratch(kind))
}

#[tauri::command]
#[specta::specta]
pub fn rename_scratch(
    state: State<'_, StoreState>,
    id: String,
    name: String,
) -> StoreResult<Vec<ScratchItem>> {
    with_store(&state, |store| store.rename_scratch(&id, &name))
}

#[tauri::command]
#[specta::specta]
pub fn delete_scratch(state: State<'_, StoreState>, id: String) -> StoreResult<Vec<ScratchItem>> {
    with_store(&state, |store| store.delete_scratch(&id))
}

#[tauri::command]
#[specta::specta]
pub fn move_scratch_to_collection(
    state: State<'_, StoreState>,
    engine: State<'_, HttpEngine>,
    id: String,
    collection_id: String,
    target_folder: String,
) -> StoreResult<TreeChange> {
    let change = with_store(&state, |store| {
        store.move_scratch_to_collection(&id, &collection_id, &target_folder)
    })?;
    // Upload grants follow the request; failing to carry them only means a new pick.
    let from = RequestLocation::Scratch { id };
    let to = RequestLocation::Collection {
        collection_id,
        path: change.path.clone().unwrap_or_default(),
    };
    if let Err(error) = engine.carry_grants(&from, &to) {
        tracing::warn!(detail = ?error.detail, "{error}");
    }
    Ok(change)
}

/// Newest first.
#[tauri::command]
#[specta::specta]
pub fn list_history(state: State<'_, StoreState>) -> StoreResult<Vec<HistoryEntry>> {
    with_store(&state, |store| Ok(store.list_history()))
}

#[tauri::command]
#[specta::specta]
pub fn clear_history(state: State<'_, StoreState>) -> StoreResult<()> {
    with_store(&state, |store| store.clear_history())
}

/// Creates a scratch request from a history snapshot.
#[tauri::command]
#[specta::specta]
pub fn restore_history_entry(state: State<'_, StoreState>, id: String) -> StoreResult<ScratchItem> {
    with_store(&state, |store| store.restore_history_entry(&id))
}
