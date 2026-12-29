//! The environment and variable tools (plan 14b, "Variables"). A secret variable gets no
//! value here: the user fills it in Papan.

use std::collections::HashSet;
use std::path::Path;

use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use super::mask;
use super::mask_detect::HIDDEN;
use super::{add_only, restore, var_guard};
use crate::error::AppError;
use crate::store::env_model::{self, VarEntry, VarTable, MAX_VARIABLES};
use crate::store::Store;

const LABEL: &str = "variables";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VariablePatch {
    name: String,
    value: Option<String>,
    enabled: Option<bool>,
    /// A secret is stored without a value; the user fills it in Papan.
    secret: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateEnvironmentArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    name: String,
    variables: Option<Vec<VariablePatch>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateEnvironmentArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// An environment's `env` from `list_environments`.
    env: String,
    name: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetVariablesArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// An environment's `env`; the collection's own variables when absent.
    env: Option<String>,
    variables: Vec<VariablePatch>,
}

fn refused(name: &str, problem: &str) -> AppError {
    AppError::invalid_input(format!("Variable `{name}` {problem}"))
}

/// The entry to store for `sent`, where `disk` is what the name holds now.
fn entry(sent: &VariablePatch, disk: Option<&VarEntry>) -> Result<VarEntry, AppError> {
    let name = &sent.name;
    let base = disk
        .cloned()
        .unwrap_or_else(|| VarEntry::new(String::new(), true, false));
    let secret = sent.secret.unwrap_or(base.secret);
    let value = sent.value.as_deref();
    let enabled = sent.enabled.unwrap_or(base.enabled);
    if base.secret && !secret {
        return Err(refused(
            name,
            "is secret. Only the user can change that, in Papan.",
        ));
    }
    if secret {
        if value.is_some_and(|value| !value.is_empty()) {
            return Err(refused(
                name,
                "is secret. The user sets its value in Papan.",
            ));
        }
        if !base.value.is_empty() {
            return Err(refused(
                name,
                "has a value. The user makes it secret in Papan, which keeps the value safe.",
            ));
        }
        return Ok(VarEntry {
            enabled,
            secret,
            ..base
        });
    }
    let value = match value {
        Some(value) => restore::value(
            &restore::named_field(LABEL, name),
            value,
            &base.value,
            |text| mask::named(name, text),
        )?,
        None => base.value.clone(),
    };
    env_model::check_value(LABEL, name, &value)?;
    Ok(VarEntry {
        value,
        enabled,
        ..base
    })
}

/// `disk` with each sent variable added or updated by name; the rest stays.
fn upsert(
    disk: &VarTable,
    sent: &[VariablePatch],
    warnings: &mut Vec<String>,
) -> Result<VarTable, AppError> {
    let mut table = disk.clone();
    let mut seen = HashSet::new();
    for variable in sent {
        let name = &variable.name;
        env_model::check_var_name(LABEL, name)?;
        if name.contains(HIDDEN) {
            return Err(restore::nothing_to_keep(LABEL));
        }
        if !seen.insert(name) {
            return Err(refused(name, "was sent twice."));
        }
        let old = disk.get(name);
        let new = entry(variable, old)?;
        if new.secret && old.is_none_or(|old| !old.secret) {
            warnings.push(format!(
                "Ask the user to set the value of `{name}` in Papan."
            ));
        }
        table.insert(name.clone(), new);
    }
    if table.len() > MAX_VARIABLES {
        return Err(AppError::invalid_input(format!(
            "There can be at most {MAX_VARIABLES} variables."
        )));
    }
    Ok(table)
}

pub fn create_environment(app_data: &Path, args: CreateEnvironmentArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = &args.collection_id;
    let wanted = args.name.trim().to_lowercase();
    let existing = store.environments(id)?;
    if let Some(taken) = existing
        .iter()
        .find(|env| env.name.to_lowercase() == wanted)
    {
        return Err(AppError::invalid_input(format!(
            "An environment with that name already exists: env `{}`.",
            taken.env
        )));
    }
    add_only::check_new_environment(&store, id, &args.name)?;
    let mut warnings = Vec::new();
    let sent = args.variables.unwrap_or_default();
    let table = upsert(&VarTable::new(), &sent, &mut warnings)?;
    var_guard::check_environment(&mut store, id, None, &table, &mut warnings)?;
    store.list_written_variables(id, None, None, &table)?;
    let env = store.create_environment_with(id, &args.name, table)?;
    Ok(json!({ "env": env, "warnings": warnings }))
}

pub fn update_environment(app_data: &Path, args: UpdateEnvironmentArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    store.ensure_changeable(&args.collection_id, "rename an environment")?;
    store.rename_environment(&args.collection_id, &args.env, &args.name)?;
    Ok(json!({ "env": args.env, "warnings": [] }))
}

pub fn set_variables(app_data: &Path, args: SetVariablesArgs) -> Result<Value, AppError> {
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = &args.collection_id;
    let names = args.variables.iter().map(|variable| &variable.name);
    add_only::check_new_variables(&store, id, args.env.as_deref(), names)?;
    let mut warnings = Vec::new();
    match &args.env {
        Some(env) => {
            let disk = store.read_environment(id, env)?.variables;
            let table = upsert(&disk, &args.variables, &mut warnings)?;
            var_guard::check_environment(&mut store, id, Some(env), &table, &mut warnings)?;
            store.list_written_variables(id, Some(env), Some(&disk), &table)?;
            store.write_environment_variables(id, env, table)?;
            Ok(json!({ "env": env, "warnings": warnings }))
        }
        None => {
            let disk = store.collection_variables(id)?;
            let table = upsert(&disk, &args.variables, &mut warnings)?;
            var_guard::check_collection(&mut store, id, &table, &mut warnings)?;
            store.list_written_variables(id, None, Some(&disk), &table)?;
            store.write_collection_variables(id, table)?;
            Ok(json!({ "collection_id": id, "warnings": warnings }))
        }
    }
}
