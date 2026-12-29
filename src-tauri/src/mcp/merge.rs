//! Applies what an assistant sent to the request on disk (plan 14b, "Merge rules"). Pure:
//! the caller reads and writes with the store lock held.

use super::mask::{self, is_hidden};
use super::mask_detect::HIDDEN;
use super::merge_auth::auth;
use super::merge_body::{body, key_values, pairs};
use super::merge_sections::{
    grpc, or_disk, scripts, section, settings, soap, subscription, url, ws,
};
use super::patch::ContentPatch;
use super::restore;
use crate::error::{AppError, ErrorCode};
use crate::store::host_guard::same_hosts;
use crate::store::types::{Auth, Body, RequestContent};

/// The content to write, and what the assistant should be told about it.
#[derive(Debug)]
pub(super) struct Merged {
    pub content: RequestContent,
    pub warnings: Vec<String>,
}

/// Merges only when `revision` is still that of the content on disk.
pub(super) fn update(
    disk: &RequestContent,
    revision: &str,
    patch: &ContentPatch,
) -> Result<Merged, AppError> {
    if mask::revision(disk) != revision {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "This request changed since you read it. Read it again, then repeat the change.",
        ));
    }
    merge(disk, patch)
}

/// `disk` with the sent parts of `patch`. For a new request `disk` is its starter content.
pub(super) fn merge(disk: &RequestContent, patch: &ContentPatch) -> Result<Merged, AppError> {
    let kind = patch.kind.unwrap_or(disk.kind);
    if kind != disk.kind {
        return Err(AppError::invalid_input("`kind` cannot be changed."));
    }
    let mut warnings = Vec::new();
    // No `..disk.clone()`: a new section must be considered here before it can be written.
    let content = RequestContent {
        method: or_disk(&patch.method, &disk.method),
        url: url("url", &patch.url, &disk.url)?,
        disabled_params: section(
            &patch.disabled_params,
            &disk.disabled_params,
            |sent, disk| pairs("disabled_params", sent, disk),
        )?,
        headers: section(&patch.headers, &disk.headers, |sent, disk| {
            key_values("headers", sent, disk, |name| name.trim().to_lowercase())
        })?,
        body: section(&patch.body, &disk.body, |sent, disk| {
            body(sent, disk, &mut warnings)
        })?,
        auth: section(&patch.auth, &disk.auth, auth)?,
        settings: section(&patch.settings, &disk.settings, settings)?,
        scripts: section(&patch.scripts, &disk.scripts, |sent, disk| {
            scripts(sent, disk, &mut warnings)
        })?,
        kind,
        soap: section(&patch.soap, &disk.soap, soap)?,
        ws: section(&patch.ws, &disk.ws, |sent, disk| {
            ws(sent, disk, &mut warnings)
        })?,
        subscription: section(&patch.subscription, &disk.subscription, |sent, disk| {
            subscription(sent, disk, &mut warnings)
        })?,
        grpc: section(&patch.grpc, &disk.grpc, |sent, disk| {
            grpc(sent, disk, &mut warnings)
        })?,
    };
    check_markers(&content, disk)?;
    check_host(&content, disk)?;
    check_tls(&content, disk, &mut warnings)?;
    check_definitions(&content, disk)?;
    Ok(Merged { content, warnings })
}

/// Sections that a newer Papan made may hold secrets that cannot be seen here.
pub(crate) fn holds_literal(content: &RequestContent) -> bool {
    content.auth == Auth::Unsupported
        || content.body == Body::Unsupported
        || is_hidden(&mask::content(content))
}

fn check_host(content: &RequestContent, disk: &RequestContent) -> Result<(), AppError> {
    // A hidden value is never removed by a merge, so only the disk needs to be checked.
    if holds_literal(disk) && !same_hosts(disk, content) {
        return Err(AppError::invalid_input(
            "The scheme, host and port cannot change while the request holds a hidden value. \
             Change it in Papan.",
        ));
    }
    Ok(())
}

/// Whether `grpc.message` holds a literal secret.
pub(super) fn hides_message(content: &RequestContent) -> bool {
    is_hidden(&mask::text(&content.grpc.message))
}

/// The definitions decide which field a member of the message is sent as, so other ones
/// could put a hidden value where others can read it.
fn check_definitions(content: &RequestContent, disk: &RequestContent) -> Result<(), AppError> {
    let (new, old) = (&content.grpc, &disk.grpc);
    let same = new.source == old.source
        && new.protos == old.protos
        && new.import_paths == old.import_paths;
    if same || !hides_message(disk) {
        return Ok(());
    }
    Err(AppError::invalid_input(
        "`grpc.source`, `grpc.protos` and `grpc.import_paths` cannot change while \
         `grpc.message` holds a hidden value. Change them in Papan.",
    ))
}

/// Without certificate checks anyone on the network can read what is sent.
fn check_tls(
    content: &RequestContent,
    disk: &RequestContent,
    warnings: &mut Vec<String>,
) -> Result<(), AppError> {
    if content.settings.verify_tls || !disk.settings.verify_tls {
        return Ok(());
    }
    if holds_literal(disk) {
        return Err(AppError::invalid_input(
            "`settings.verify_tls` cannot be turned off while the request holds a hidden value. \
             Change it in Papan.",
        ));
    }
    warnings.push(
        "`settings.verify_tls` is off, so anyone on the network can read this request. \
         Tell the user."
            .to_string(),
    );
    Ok(())
}

/// The last check for a marker in a field that is never hidden, such as a header name.
fn check_markers(content: &RequestContent, disk: &RequestContent) -> Result<(), AppError> {
    let on_disk = marked_strings(disk)?;
    match marked_strings(content)?
        .into_iter()
        .find(|(_, text)| !on_disk.iter().any(|(_, known)| known == text))
    {
        Some((field, _)) => Err(restore::nothing_to_keep(&field)),
        None => Ok(()),
    }
}

/// The field and text of every string of `content` that contains [`HIDDEN`].
fn marked_strings(content: &RequestContent) -> Result<Vec<(String, String)>, AppError> {
    fn collect(field: &str, value: serde_json::Value, found: &mut Vec<(String, String)>) {
        match value {
            serde_json::Value::String(text) if text.contains(HIDDEN) => {
                found.push((field.to_string(), text));
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    collect(field, item, found);
                }
            }
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    collect(&format!("{field}.{key}"), value, found);
                }
            }
            _ => {}
        }
    }
    let value = serde_json::to_value(content).map_err(|source| {
        AppError::internal("Could not check the request.").with_detail(source.to_string())
    })?;
    let mut found = Vec::new();
    collect("content", value, &mut found);
    Ok(found)
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "merge_rows_tests.rs"]
mod rows_tests;

#[cfg(test)]
#[path = "merge_secret_tests.rs"]
mod secret_tests;

#[cfg(test)]
#[path = "merge_store_tests.rs"]
mod store_tests;
