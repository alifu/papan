//! The scripts that run when a request is sent, and those left out because an AI assistant
//! wrote them and the user has not approved them.

use crate::error::AppError;
use crate::script::Script;
use crate::store::approvals::{Unapproved, UnapprovedScripts};
use crate::store::types::{RequestLocation, Scripts};
use crate::store::Store;

const REQUEST_LABEL: &str = "request";

/// The scripts of one send, outer → inner.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chains {
    pub pre_request: Vec<Script>,
    pub post_response: Vec<Script>,
    /// One line for each script left out because the user has not approved it.
    pub notices: Vec<String>,
}

fn has_code(scripts: &[Script]) -> bool {
    scripts
        .iter()
        .any(|script| !script.source.trim().is_empty())
}

impl Chains {
    pub fn has_pre(&self) -> bool {
        has_code(&self.pre_request)
    }

    pub fn has_post(&self) -> bool {
        has_code(&self.post_response)
    }
}

/// Every folder above a request file: `a/b/r.http.yaml` → `a`, `a/b`.
pub fn folders_of(path: &str) -> Vec<String> {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    (1..parts.len()).map(|end| parts[..end].join("/")).collect()
}

/// Collection, each folder on the path, then the request (scratch: the request only).
/// `request` is the draft's own scripts, not the file on disk. Scripts that wait for the
/// user's approval are left out and named in `notices`.
pub fn collect_chains(
    store: &Store,
    location: &RequestLocation,
    request: &Scripts,
) -> Result<Chains, AppError> {
    let mut sources: Vec<(String, Scripts)> = Vec::new();
    if let RequestLocation::Collection {
        collection_id,
        path,
    } = location
    {
        if !store.scripts_trusted(collection_id) {
            // Scripts of a collection that came from outside do not run until trusted.
            return Ok(Chains::default());
        }
        let collection = store.collection(collection_id)?;
        sources.push(("collection".into(), collection.read_collection_scripts()?));
        for folder in folders_of(path) {
            let scripts = collection.read_folder_scripts(&folder)?;
            sources.push((format!("folder {folder}"), scripts));
        }
    }
    sources.push((REQUEST_LABEL.into(), request.clone()));
    let unapproved = store.approvals().load();
    let on_disk = store.unapproved_in_file(location, &unapproved);
    let mut chains = Chains::default();
    for (label, scripts) in sources.into_iter().filter(|(_, s)| s.enabled) {
        // An unsaved edit of an unapproved script is no more reviewed than the script.
        let disk = if label == REQUEST_LABEL {
            on_disk
        } else {
            UnapprovedScripts::default()
        };
        let phases = [
            (scripts.pre_request, disk.pre_request, "pre-request"),
            (scripts.post_response, disk.post_response, "post-response"),
        ];
        let [pre, post] = phases.map(|(source, edited, phase)| {
            let has_code = !source.trim().is_empty();
            if unapproved.blocks(&source) || (edited && has_code) {
                chains
                    .notices
                    .push(skipped_notice(&label, phase, &unapproved));
                return None;
            }
            Some(Script::new(label.clone(), source))
        });
        chains.pre_request.extend(pre);
        chains.post_response.extend(post);
    }
    Ok(chains)
}

fn skipped_notice(label: &str, phase: &str, unapproved: &Unapproved) -> String {
    let why = match unapproved {
        Unapproved::Listed(_) => {
            "an AI assistant wrote it. Review it under Scripts and approve it to run it."
        }
        Unapproved::Unreadable => "Papan cannot read which scripts are approved.",
    };
    format!("The {phase} script of the {label} did not run: {why}")
}
