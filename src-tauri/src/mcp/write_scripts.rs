//! Folder and collection scripts for the tools (plan 14b, "Scripts and trust"). Nothing
//! here runs a script or changes what is trusted.

use std::path::Path;

use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use super::mask_detect::HIDDEN;
use super::patch::ScriptsPatch;
use super::{mask, merge_sections, restore};
use crate::error::{AppError, ErrorCode};
use crate::store::types::{ScriptTarget, Scripts};
use crate::store::Store;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetScriptsArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// A folder node's `path`; the collection's own scripts when absent.
    #[serde(default)]
    folder: Option<String>,
}

pub fn get_scripts(app_data: &Path, args: GetScriptsArgs) -> Result<Value, AppError> {
    let collection_id = args.collection_id;
    let target = match args.folder.filter(|path| !path.is_empty()) {
        Some(path) => ScriptTarget::Folder {
            collection_id,
            path,
        },
        None => ScriptTarget::Collection { collection_id },
    };
    let disk = Store::open_existing(app_data)?.read_scripts(&target)?;
    Ok(json!({
        "scripts": mask::scripts(&disk),
        "revision": mask::scripts_revision(&disk),
    }))
}

/// `disk` with the sent parts, restoring what was hidden.
pub(super) fn merged(
    disk: &Scripts,
    sent: &ScriptsPatch,
    warnings: &mut Vec<String>,
) -> Result<Scripts, AppError> {
    let scripts = merge_sections::scripts(sent, disk, warnings)?;
    for (field, new, old) in [
        (
            "scripts.pre_request",
            &scripts.pre_request,
            &disk.pre_request,
        ),
        (
            "scripts.post_response",
            &scripts.post_response,
            &disk.post_response,
        ),
    ] {
        if new.contains(HIDDEN) && !old.contains(HIDDEN) {
            return Err(restore::nothing_to_keep(field));
        }
    }
    Ok(scripts)
}

/// [`merged`] for scripts already on disk, only when `revision` still matches them.
pub(super) fn updated(
    disk: &Scripts,
    sent: Option<&ScriptsPatch>,
    revision: Option<&str>,
    warnings: &mut Vec<String>,
) -> Result<Scripts, AppError> {
    let Some(sent) = sent else {
        return Ok(disk.clone());
    };
    let Some(revision) = revision else {
        return Err(AppError::invalid_input(
            "`revision` from get_scripts is required to change scripts.",
        ));
    };
    if mask::scripts_revision(disk) != revision {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "These scripts changed since you read them. Read them again, then repeat the change.",
        ));
    }
    merged(disk, sent, warnings)
}
