//! Tauri commands for pending removals. Only the app has these: the MCP server can add to
//! the list and nothing else.

use std::collections::BTreeSet;
use std::path::Path;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::removals::{PendingRemoval, RemovalChoice, RemovalOutcome};
use super::types::{CollectionChanged, CollectionsChanged};
use super::StoreState;
use crate::error::AppError;

/// Moves one path to the system Trash. On macOS without Finder, which would ask for
/// permission to be automated.
fn system_trash(path: &Path) -> Result<(), AppError> {
    #[allow(unused_mut)]
    let mut context = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    context.delete(path).map_err(|source| {
        AppError::new(
            crate::error::ErrorCode::Io,
            "Could not move it to the Trash.",
        )
        .with_detail(format!("{}: {source}", path.display()))
    })
}

fn logged<T>(result: Result<T, AppError>) -> Result<T, AppError> {
    if let Err(error) = &result {
        tracing::warn!(code = ?error.code, detail = ?error.detail, "{error}");
    }
    result
}

#[tauri::command]
#[specta::specta]
pub fn pending_removals(state: State<'_, StoreState>) -> Result<Vec<PendingRemoval>, AppError> {
    logged(state.lock_store().pending_removals())
}

/// Tells the frontend which collections changed: our own writes raise no watcher event.
/// Watchers of removed collections are stopped.
fn announce(state: &StoreState, app: &AppHandle, outcome: &RemovalOutcome) {
    let open = state.lock_store().collection_ids();
    let changed: BTreeSet<&String> = outcome
        .removed
        .iter()
        .map(|item| &item.collection_id)
        .collect();
    for id in changed {
        let emitted = if open.contains(id) {
            let collection_id = id.clone();
            CollectionChanged { collection_id }.emit(app)
        } else {
            // Dropped after the lock is released: the watcher's callback takes the store.
            let stopped = state.lock_watchers().remove(id);
            drop(stopped);
            CollectionsChanged {}.emit(app)
        };
        if let Err(error) = emitted {
            tracing::warn!(%error, "could not announce a removal");
        }
    }
}

/// The user's decision to move what they selected to the Trash.
#[tauri::command]
#[specta::specta]
pub fn remove_marked(
    state: State<'_, StoreState>,
    app: AppHandle,
    choices: Vec<RemovalChoice>,
) -> Result<RemovalOutcome, AppError> {
    let outcome = logged(state.lock_store().remove_marked(&choices, &system_trash))?;
    announce(&state, &app, &outcome);
    Ok(outcome)
}

/// The user accepts an item that changed after it was marked.
#[tauri::command]
#[specta::specta]
pub fn reconfirm_removal(
    state: State<'_, StoreState>,
    choice: RemovalChoice,
) -> Result<(), AppError> {
    logged(state.lock_store().reconfirm_removal(&choice))
}

/// Takes items off the list without touching their files.
#[tauri::command]
#[specta::specta]
pub fn dismiss_removals(state: State<'_, StoreState>, ids: Vec<String>) -> Result<(), AppError> {
    logged(state.lock_store().dismiss_removals(&ids))
}
