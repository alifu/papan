//! What the read tools return. A new [`Store`] per call, so collections opened or closed
//! in the app are seen. Nothing here writes to a collection or returns a secret.

use std::path::Path;

use serde_json::{json, Value};

use super::mask;
use crate::error::AppError;
use crate::store::env_model::VarTable;
use crate::store::types::RequestLocation;
use crate::store::Store;

fn to_value<T: serde::Serialize>(value: T) -> Result<Value, AppError> {
    serde_json::to_value(value).map_err(|source| {
        AppError::internal("Could not encode the result.").with_detail(source.to_string())
    })
}

/// A secret variable is reported by name only, whatever its file holds.
fn variables(table: &VarTable) -> Value {
    table
        .iter()
        .map(|(name, entry)| {
            let mut shown = json!({ "enabled": entry.enabled, "secret": entry.secret });
            if !entry.secret {
                shown["value"] = json!(mask::named(name, &entry.value));
            }
            (name.clone(), shown)
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// Every open collection with its folder and request tree.
pub fn list_collections(app_data: &Path) -> Result<Value, AppError> {
    let store = Store::open_existing(app_data)?;
    // Not `Store::list_collections`: that sweeps temp files the running app may be using.
    let trees = store
        .collection_ids()
        .iter()
        .map(|id| store.read_tree(id))
        .collect::<Result<Vec<_>, _>>()?;
    to_value(trees)
}

pub fn get_request(app_data: &Path, collection_id: &str, path: &str) -> Result<Value, AppError> {
    let doc = Store::open_existing(app_data)?.read_request(&RequestLocation::Collection {
        collection_id: collection_id.into(),
        path: path.into(),
    })?;
    Ok(json!({
        "name": doc.name,
        "content": to_value(mask::content(&doc.content))?,
        "revision": mask::revision(&doc.content),
    }))
}

pub fn list_environments(app_data: &Path, collection_id: &str) -> Result<Value, AppError> {
    let store = Store::open_existing(app_data)?;
    Ok(json!({
        "environments": to_value(store.environments(collection_id)?)?,
        "collection_variables": variables(&store.collection_variables(collection_id)?),
    }))
}

pub fn get_environment(app_data: &Path, collection_id: &str, env: &str) -> Result<Value, AppError> {
    let file = Store::open_existing(app_data)?.read_environment(collection_id, env)?;
    Ok(json!({ "name": file.name, "variables": variables(&file.variables) }))
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
