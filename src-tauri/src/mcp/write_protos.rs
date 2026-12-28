//! `write_protos` (plan 14b): `.proto` files for the gRPC requests of a collection. The
//! definitions decide which field a member of a saved message is sent as, so a change of
//! them is reported, and refused where it could move a hidden value.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use super::mask;
use super::mask_detect::{has_userinfo, is_token_like};
use super::merge::hides_message;
use super::var_guard::request_paths;
use crate::engine::grpc::protos::{
    self, compile, load, ConfinedSource, Loaded, MAX_FILES, PROTO_SUFFIX,
};
use crate::error::AppError;
use crate::store::add_only::refusal;
use crate::store::fsio::{self, MAX_FILE_BYTES};
use crate::store::grpc_protos::{pending_files, write_files, ProtoFile};
use crate::store::paths;
use crate::store::types::{GrpcSettings, GrpcSource, RequestKind, RequestLocation};
use crate::store::Store;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriteProtosArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    files: Vec<ProtoText>,
    /// Overwrite files that have other content.
    #[serde(default)]
    replace: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProtoText {
    /// Relative to the protos folder, with `/`, ending in `.proto`.
    path: String,
    text: String,
}

fn check_file(file: &ProtoText) -> Result<(), AppError> {
    let path = &file.path;
    let refused = |reason: &str| Err(AppError::invalid_input(format!("`{path}` {reason}")));
    // ASCII only: file systems disagree on which other names are the same.
    if !path.is_ascii() || !path.ends_with(PROTO_SUFFIX) || paths::segments(path).is_err() {
        return refused(
            "is not allowed: use a relative ASCII path inside the protos folder, ending in .proto.",
        );
    }
    if file.text.len() as u64 > MAX_FILE_BYTES {
        return refused("is larger than 5 MiB.");
    }
    if is_token_like(&file.text) || has_userinfo(&file.text) {
        return refused("holds what looks like a literal secret. Remove it.");
    }
    Ok(())
}

/// Checks everything that does not need the disk.
fn check_files(files: &[ProtoText]) -> Result<(), AppError> {
    if files.len() > MAX_FILES {
        return Err(AppError::invalid_input(format!(
            "At most {MAX_FILES} files can be written at once."
        )));
    }
    files.iter().try_for_each(check_file)?;
    let mut names = HashSet::new();
    for file in files {
        if !names.insert(file.path.to_lowercase()) {
            return Err(AppError::invalid_input(format!(
                "`{}` was sent more than once.",
                file.path
            )));
        }
    }
    let in_a_file = |file: &&ProtoText| {
        let lower = file.path.to_lowercase();
        let mut folders = lower.match_indices('/').map(|(at, _)| &lower[..at]);
        folders.any(|folder| names.contains(folder))
    };
    match files.iter().find(in_a_file) {
        Some(file) => Err(AppError::invalid_input(format!(
            "`{}` uses another sent file as its folder.",
            file.path
        ))),
        None => Ok(()),
    }
}

/// A saved request whose definitions the write changes.
struct Affected {
    path: String,
    had_definitions: bool,
    after: Result<Loaded, AppError>,
}

fn loaded(
    source: Result<ConfinedSource, AppError>,
    grpc: &GrpcSettings,
) -> Result<Loaded, AppError> {
    let source = source?;
    let names = grpc.protos.iter().map(|rel| source.name_of(rel));
    load(&source, &names.collect::<Result<Vec<_>, _>>()?)
}

/// The requests whose definitions are not the same once `pending` is written. A request
/// that cannot be read cannot be sent either, so it is skipped.
fn affected(
    store: &mut Store,
    id: &str,
    root: &Path,
    pending: &HashMap<String, String>,
) -> Result<Vec<Affected>, AppError> {
    let mut found = Vec::new();
    for path in request_paths(store, id)? {
        let location = RequestLocation::Collection {
            collection_id: id.to_string(),
            path: path.clone(),
        };
        let Ok(doc) = store.read_request(&location) else {
            continue;
        };
        let grpc = &doc.content.grpc;
        if doc.content.kind != RequestKind::Grpc || grpc.source != GrpcSource::Protos {
            continue;
        }
        let imports = &grpc.import_paths;
        let before = loaded(ConfinedSource::new(root, imports), grpc).ok();
        let after = loaded(
            ConfinedSource::planned(root, imports, pending.clone()),
            grpc,
        );
        if before.as_ref().map(Loaded::key) == after.as_ref().ok().map(Loaded::key) {
            continue;
        }
        if before.is_some() && store.is_add_only(id) {
            return Err(refusal(&format!(
                "change the definitions that request `{path}` compiles to"
            )));
        }
        if hides_message(&doc.content) {
            return Err(AppError::invalid_input(format!(
                "Request `{path}` holds a hidden value in its message, and these files would \
                 change how it is sent. Change them in Papan."
            )));
        }
        found.push(Affected {
            path,
            had_definitions: before.is_some(),
            after,
        });
    }
    Ok(found)
}

fn warnings(files: &[ProtoText], affected: Vec<Affected>) -> Vec<String> {
    let mut found: Vec<String> = files
        .iter()
        .filter(|file| file.text.len() > protos::MAX_FILE_BYTES)
        .map(|file| {
            format!(
                "`{}` is larger than 1 MiB, so Papan cannot compile it.",
                file.path
            )
        })
        .collect();
    let changed: Vec<String> = affected
        .iter()
        .filter(|request| request.had_definitions)
        .map(|request| format!("`{}`", request.path))
        .collect();
    if !changed.is_empty() {
        found.push(format!(
            "The definitions of these saved requests changed, so they may send something else: \
             {}. Tell the user.",
            changed.join(", ")
        ));
    }
    for Affected { path, after, .. } in affected {
        if let Err(error) = after.and_then(|loaded| compile(&loaded)) {
            let message = mask::plain(&error.message);
            found.push(format!("The protos of `{path}` do not compile: {message}"));
        }
    }
    found
}

pub fn write_protos(app_data: &Path, args: WriteProtosArgs) -> Result<Value, AppError> {
    check_files(&args.files)?;
    let mut store = Store::open_existing(app_data)?;
    let _exclusive = store.exclusive()?;
    let id = args.collection_id;
    let root = store.protos_root(&RequestLocation::Collection {
        collection_id: id.clone(),
        path: String::new(),
    })?;
    let files = args.files.iter().map(|file| ProtoFile {
        rel: file.path.clone(),
        bytes: file.text.clone().into_bytes(),
    });
    // Add-only looks at every file that differs, to refuse it with its own error.
    let add_only = store.is_add_only(&id);
    let pending = pending_files(&root, files.collect(), args.replace || add_only)?;
    if add_only {
        let replaced = pending
            .iter()
            .find(|file| !fsio::is_missing(&root.join(&file.rel)));
        if let Some(file) = replaced {
            return Err(refusal(&format!("replace the file `{}`", file.rel)));
        }
    }
    let texts = args
        .files
        .iter()
        .map(|file| (file.path.to_lowercase(), file.text.clone()))
        .collect();
    let affected = affected(&mut store, &id, &root, &texts)?;
    write_files(&root, &pending)?;
    let written: Vec<&str> = pending.iter().map(|file| file.rel.as_str()).collect();
    Ok(json!({
        "collection_id": id,
        "written": written,
        "warnings": warnings(&args.files, affected),
    }))
}
