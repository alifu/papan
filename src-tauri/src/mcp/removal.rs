//! `mark_for_removal` (plan 14b): adds to the list that the user reviews in Papan. Nothing
//! here deletes anything.

use std::path::Path;

use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::error::AppError;
use crate::store::removals::RemovalTarget;
use crate::store::Store;

const MAX_ITEMS: usize = 1000;
const NOTE: &str = "Nothing was deleted. Tell the user to open Pending removals in Papan, where they select what goes to the system Trash.";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MarkForRemovalArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// What to list for removal.
    items: Vec<Item>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Item {
    Request {
        /// A request node's `path` from `list_collections`.
        path: String,
    },
    Folder {
        /// A folder node's `path` from `list_collections`.
        path: String,
    },
    Environment {
        /// An environment's `env` from `list_environments`.
        env: String,
    },
    /// The whole collection.
    Collection {},
}

impl From<Item> for RemovalTarget {
    fn from(item: Item) -> Self {
        match item {
            Item::Request { path } => Self::Request { path },
            Item::Folder { path } => Self::Folder { path },
            Item::Environment { env } => Self::Environment { env },
            Item::Collection {} => Self::Collection,
        }
    }
}

pub fn mark_for_removal(app_data: &Path, args: MarkForRemovalArgs) -> Result<Value, AppError> {
    if args.items.is_empty() || args.items.len() > MAX_ITEMS {
        let message = format!("Send 1 to {MAX_ITEMS} items.");
        return Err(AppError::invalid_input(message));
    }
    let targets: Vec<RemovalTarget> = args.items.into_iter().map(Into::into).collect();
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    store.ensure_changeable(&args.collection_id, "list anything for removal")?;
    let marked = store.mark_for_removal(&args.collection_id, &targets)?;
    Ok(json!({
        "marked": marked.added,
        "already_listed": marked.already_listed,
        "note": NOTE,
    }))
}

#[cfg(test)]
#[path = "removal_tests.rs"]
mod tests;
