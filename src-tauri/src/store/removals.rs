//! `<app data>/removals.json`: what an AI assistant asked over MCP to remove. Marking
//! deletes nothing. The MCP tools can only add to the list; moving items to the system
//! Trash, and taking them off the list, are app commands.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use super::collection::Collection;
use super::conflict::changed_on_disk;
use super::removal_changes::{changes, shape, RemovalChange, Shape};
use super::removal_files::{self, disk_path, display_name, Item};
use super::tree_ops::forget_in_order;
use super::{fsio, Store};
use crate::error::{AppError, ErrorCode};

const REMOVALS_FILE: &str = "removals.json";
pub(super) const WATCHED_FILE: &str = REMOVALS_FILE;
const MAX_LISTED: usize = 5000;
const CHANGED: &str = "It changed. Review it and confirm it again.";
const UNREADABLE: &str = "Papan cannot check it, so it was not moved.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RemovalTarget {
    Request { path: String },
    Folder { path: String },
    Environment { env: String },
    Collection,
}

impl RemovalTarget {
    /// Containers go before what they contain.
    fn rank(&self) -> usize {
        match self {
            Self::Collection => 0,
            Self::Folder { path } => 1 + path.matches('/').count(),
            Self::Request { .. } | Self::Environment { .. } => usize::MAX,
        }
    }

    /// Whether moving this one also moves `other` of the same collection.
    fn contains(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Collection, _) => true,
            (
                Self::Folder { path },
                Self::Request { path: inner } | Self::Folder { path: inner },
            ) => inner
                .strip_prefix(path.as_str())
                .is_some_and(|rest| rest.starts_with('/')),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    id: String,
    collection_id: String,
    target: RemovalTarget,
    /// The item's content when it was marked, or when the user confirmed a change.
    hash: String,
    /// Its files then, to show what changed.
    #[serde(default)]
    shape: Shape,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RemovalsFile {
    items: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum RemovalState {
    Ready,
    /// Changed since it was marked: the user must confirm it again.
    Changed,
    Gone,
    /// It is there but cannot be checked, so it cannot be removed.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PendingRemoval {
    pub id: String,
    pub collection_id: String,
    pub collection_name: String,
    pub target: RemovalTarget,
    pub name: String,
    /// The name can be anything; this is what is moved.
    pub disk_path: String,
    pub requests: u32,
    pub environments: u32,
    /// Since it was marked, for the user who confirms a change.
    pub changes: Vec<RemovalChange>,
    pub state: RemovalState,
    /// Names the content shown to the user, to be sent back with their choice.
    pub seen: String,
    /// Only Papan's files are moved; the folder stays with the rest.
    pub keeps_other_files: bool,
}

impl PendingRemoval {
    pub fn choice(&self) -> RemovalChoice {
        RemovalChoice {
            id: self.id.clone(),
            seen: self.seen.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
pub struct RemovalChoice {
    pub id: String,
    pub seen: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct RemovalFailure {
    pub id: String,
    pub message: String,
}

#[derive(Debug, Default, Serialize, Type)]
pub struct RemovalOutcome {
    pub removed: Vec<PendingRemoval>,
    pub failed: Vec<RemovalFailure>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Marked {
    pub added: usize,
    pub already_listed: usize,
}

/// Moves one path to the Trash.
pub type Trash<'a> = dyn Fn(&Path) -> Result<(), AppError> + 'a;

/// Nothing is cached: the MCP server is another process. Changes run with the store lock.
struct List(PathBuf);

impl List {
    fn read(&self) -> Result<RemovalsFile, AppError> {
        if fsio::is_missing(&self.0) {
            return Ok(RemovalsFile::default());
        }
        let unreadable = |detail: String| {
            let message = format!(
                "Papan cannot read the list of pending removals. Delete {} to start over.",
                self.0.display()
            );
            AppError::new(ErrorCode::Io, message).with_detail(detail)
        };
        let bytes = fsio::read_bounded(&self.0).map_err(|e| unreadable(e.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|source| unreadable(source.to_string()))
    }

    fn save(&self, items: Vec<Entry>) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(&RemovalsFile { items }).map_err(|source| {
            AppError::internal("Could not save the pending removals.")
                .with_detail(source.to_string())
        })?;
        if bytes.len() as u64 > fsio::MAX_FILE_BYTES {
            return Err(too_many());
        }
        fsio::write_atomic(&self.0, &bytes).map(|_| ())
    }

    fn drop_ids(&self, ids: &[String]) -> Result<(), AppError> {
        let items = self.read()?.items.into_iter();
        self.save(items.filter(|entry| !ids.contains(&entry.id)).collect())
    }
}

fn too_many() -> AppError {
    AppError::invalid_input(
        "Too many items wait for removal. Ask the user to review them in Papan.",
    )
}

impl Store {
    fn removal_list(&self) -> List {
        List(self.app_data().join(REMOVALS_FILE))
    }

    /// `NotFound` only when nothing is there any more.
    fn removal_item(&self, entry: &Entry) -> Result<(Collection, Item), AppError> {
        let collection = self.collection(&entry.collection_id)?;
        let item = removal_files::item(&collection, &entry.target).map_err(|error| {
            if fsio::is_missing(&disk_path(&collection, &entry.target)) {
                return AppError::not_found("It no longer exists.");
            }
            AppError::new(ErrorCode::Io, UNREADABLE).with_detail(error.to_string())
        })?;
        Ok((collection, item))
    }

    fn pending(&self, entry: &Entry) -> PendingRemoval {
        let collection = self.collection(&entry.collection_id).ok();
        let found = self.removal_item(entry).map(|(_, item)| item);
        let state = match &found {
            Ok(item) if item.hash == entry.hash => RemovalState::Ready,
            Ok(_) => RemovalState::Changed,
            Err(error) if error.code == ErrorCode::NotFound => RemovalState::Gone,
            Err(_) => RemovalState::Unreadable,
        };
        let item = found.ok();
        let changed = item.as_ref().filter(|_| state == RemovalState::Changed);
        PendingRemoval {
            id: entry.id.clone(),
            collection_id: entry.collection_id.clone(),
            collection_name: collection.as_ref().map_or_else(
                || "Closed collection".to_string(),
                |found| found.name.clone(),
            ),
            name: collection
                .as_ref()
                .map_or_else(String::new, |found| display_name(found, &entry.target)),
            disk_path: collection.as_ref().map_or_else(String::new, |found| {
                disk_path(found, &entry.target).display().to_string()
            }),
            requests: item.as_ref().map_or(0, Item::requests),
            environments: item.as_ref().map_or(0, Item::environments),
            changes: collection
                .as_ref()
                .zip(changed)
                .map(|(found, item)| changes(&entry.shape, &shape(&found.root, &item.files)))
                .unwrap_or_default(),
            target: entry.target.clone(),
            state,
            keeps_other_files: item.as_ref().is_some_and(|i| i.keeps_other_files),
            seen: item.map(|i| i.hash).unwrap_or_default(),
        }
    }

    /// Adds `targets` to the list. All are checked first. An item listed already keeps
    /// what it looked like then, so marking again never accepts a change.
    pub fn mark_for_removal(
        &mut self,
        collection_id: &str,
        targets: &[RemovalTarget],
    ) -> Result<Marked, AppError> {
        let _exclusive = self.exclusive()?;
        let collection = self.collection(collection_id)?;
        let mut items = self.removal_list().read()?.items;
        let mut marked = Marked::default();
        for target in targets {
            let item = removal_files::item(&collection, target)?;
            let listed = items
                .iter()
                .any(|e| e.collection_id == collection_id && e.target == *target);
            if listed {
                marked.already_listed += 1;
                continue;
            }
            marked.added += 1;
            items.push(Entry {
                id: uuid::Uuid::new_v4().to_string(),
                collection_id: collection_id.to_string(),
                target: target.clone(),
                shape: shape(&collection.root, &item.files),
                hash: item.hash,
            });
        }
        if items.len() > MAX_LISTED {
            return Err(too_many());
        }
        self.removal_list().save(items)?;
        Ok(marked)
    }

    pub fn pending_removals(&self) -> Result<Vec<PendingRemoval>, AppError> {
        let items = self.removal_list().read()?.items;
        Ok(items.iter().map(|entry| self.pending(entry)).collect())
    }

    /// The user accepts the item as it is now. Refused unless it is still what they saw.
    pub fn reconfirm_removal(&mut self, choice: &RemovalChoice) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        let list = self.removal_list();
        let mut items = list.read()?.items;
        let at = items.iter().position(|entry| entry.id == choice.id);
        let at = at.ok_or_else(|| AppError::not_found("That removal is no longer pending."))?;
        let (collection, item) = self.removal_item(&items[at])?;
        if item.hash != choice.seen {
            return Err(changed_on_disk());
        }
        items[at].hash = item.hash;
        items[at].shape = shape(&collection.root, &item.files);
        list.save(items)
    }

    /// Takes items off the list; their files are untouched.
    pub fn dismiss_removals(&mut self, ids: &[String]) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        self.removal_list().drop_ids(ids)
    }

    /// Moves the chosen items to the Trash. Each must still be what the user saw and what
    /// was marked; all are checked before the first one is moved.
    pub fn remove_marked(
        &mut self,
        choices: &[RemovalChoice],
        trash: &Trash<'_>,
    ) -> Result<RemovalOutcome, AppError> {
        let _exclusive = self.exclusive()?;
        let entries = self.removal_list().read()?.items;
        let mut outcome = RemovalOutcome::default();
        let mut checked = Vec::new();
        for choice in choices {
            let Some(entry) = entries.iter().find(|entry| entry.id == choice.id) else {
                continue;
            };
            let shown = self.pending(entry);
            let refusal = match shown.state {
                RemovalState::Gone => Some("It no longer exists."),
                RemovalState::Unreadable => Some(UNREADABLE),
                RemovalState::Ready if shown.seen == choice.seen => None,
                _ => Some(CHANGED),
            };
            match refusal {
                Some(message) => outcome.failed.push(RemovalFailure {
                    id: entry.id.clone(),
                    message: message.to_string(),
                }),
                None => checked.push((entry, shown)),
            }
        }
        checked.sort_by_key(|(entry, _)| entry.target.rank());
        for (entry, shown) in checked {
            let went_along = outcome.removed.iter().any(|done| {
                done.collection_id == entry.collection_id && done.target.contains(&entry.target)
            });
            if went_along {
                outcome.removed.push(shown);
                continue;
            }
            match self.move_to_trash(entry, trash) {
                Ok(()) => outcome.removed.push(shown),
                Err(error) => {
                    tracing::warn!(detail = ?error.detail, "{error}");
                    outcome.failed.push(RemovalFailure {
                        id: entry.id.clone(),
                        message: error.message,
                    });
                }
            }
        }
        self.forget_removed(&outcome.removed)?;
        Ok(outcome)
    }

    /// An item that vanished in the meantime is already done.
    fn move_to_trash(&mut self, entry: &Entry, trash: &Trash<'_>) -> Result<(), AppError> {
        // Looked up again: it may have changed while the items before it were moved.
        let item = match self.removal_item(entry) {
            Ok((_, item)) if item.hash == entry.hash => item,
            Ok(_) => return Err(AppError::invalid_input(CHANGED)),
            Err(error) if error.code == ErrorCode::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let id = entry.collection_id.as_str();
        self.change(id, |collection| {
            item.moves.iter().try_for_each(|path| trash(path))?;
            match &entry.target {
                RemovalTarget::Request { path } | RemovalTarget::Folder { path } => {
                    forget_in_order(collection, path)
                }
                RemovalTarget::Environment { .. } | RemovalTarget::Collection => Ok(()),
            }
        })?;
        if entry.target == RemovalTarget::Collection {
            self.close_collection(id)?;
        }
        Ok(())
    }

    /// Unlists what was removed, and whatever else was in a removed collection.
    fn forget_removed(&self, removed: &[PendingRemoval]) -> Result<(), AppError> {
        let list = self.removal_list();
        let gone = |entry: &Entry| {
            removed.iter().any(|done| {
                done.id == entry.id
                    || (done.target == RemovalTarget::Collection
                        && done.collection_id == entry.collection_id)
            })
        };
        let items = list.read()?.items.into_iter();
        list.save(items.filter(|entry| !gone(entry)).collect())
    }
}

#[cfg(test)]
#[path = "removals_tests.rs"]
mod tests;
