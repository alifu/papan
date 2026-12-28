//! `<app data>/add-only.json`: collections that an AI assistant may only add to. Over MCP
//! nothing that exists in them is changed or listed for removal. Only the app switches it.
//! A file that cannot be read makes every collection add-only.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{fsio, Store};
use crate::error::{AppError, ErrorCode};

const ADD_ONLY_FILE: &str = "add-only.json";

#[derive(Debug, Default, Serialize, Deserialize)]
struct AddOnlyFile {
    add_only: BTreeSet<String>,
}

fn path_in(app_data: &Path) -> PathBuf {
    app_data.join(ADD_ONLY_FILE)
}

fn read(path: &Path) -> Result<BTreeSet<String>, AppError> {
    if fsio::is_missing(path) {
        return Ok(BTreeSet::new());
    }
    let unreadable = |detail: String| {
        AppError::new(
            ErrorCode::Io,
            format!(
                "Papan cannot read which collections are add-only, so all of them are. \
                 Restore or delete {}.",
                path.display()
            ),
        )
        .with_detail(detail)
    };
    let bytes = fsio::read_bounded(path).map_err(|e| unreadable(e.to_string()))?;
    serde_json::from_slice::<AddOnlyFile>(&bytes)
        .map(|file| file.add_only)
        .map_err(|source| unreadable(source.to_string()))
}

/// What an MCP tool answers when it would change `what` in an add-only collection.
pub fn refusal(what: &str) -> AppError {
    AppError::invalid_input(format!(
        "This collection is add-only: you may add new things but not {what}. \
         The user can turn add-only off in Papan, in the collection's menu."
    ))
}

impl Store {
    /// Read from disk each time: the MCP server is another process.
    pub fn is_add_only(&self, collection_id: &str) -> bool {
        read(&path_in(self.app_data())).map_or_else(
            |error| {
                tracing::warn!(detail = ?error.detail, "{error}");
                true
            },
            |set| set.contains(collection_id),
        )
    }

    /// The user's switch in the app. No MCP tool calls this.
    pub fn set_add_only(&self, collection_id: &str, on: bool) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        self.collection_root(collection_id)?;
        let path = path_in(self.app_data());
        let mut set = read(&path)?;
        let changed = if on {
            set.insert(collection_id.to_string())
        } else {
            set.remove(collection_id)
        };
        if !changed {
            return Ok(());
        }
        let bytes =
            serde_json::to_vec_pretty(&AddOnlyFile { add_only: set }).map_err(|source| {
                AppError::internal("Could not save add-only collections.")
                    .with_detail(source.to_string())
            })?;
        fsio::write_atomic(&path, &bytes).map(|_| ())
    }

    /// Call with the store lock held.
    pub(crate) fn ensure_changeable(
        &self,
        collection_id: &str,
        what: &str,
    ) -> Result<(), AppError> {
        if self.is_add_only(collection_id) {
            return Err(refusal(what));
        }
        Ok(())
    }
}
