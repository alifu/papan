//! A change of a request that is based on what its file holds (plan 14b): read, changed
//! and written in one step with the store lock held. These are for the MCP tools: a script
//! or an address they add or change needs the user's approval.

use super::approvals::ScriptApprovals;
use super::collection::Collection;
use super::fsio;
use super::host_approvals::HostApprovals;
use super::model::{self, RequestFile};
use super::paths;
use super::protocol_model;
use super::types::{RequestContent, RequestDoc, RequestKind, RequestLocation};
use super::Store;
use crate::error::AppError;

/// Where what the tools add is listed for approval.
struct Approvals {
    scripts: ScriptApprovals,
    hosts: HostApprovals,
}

impl Approvals {
    fn require(&self, old: &RequestContent, new: &RequestContent) -> Result<(), AppError> {
        self.scripts.require(&old.scripts, &new.scripts)?;
        self.hosts.require(old, new)
    }
}

/// `file` changed, or `None` when that makes no difference. New scripts and addresses are
/// listed for approval.
fn changed(
    file: &RequestFile,
    approvals: &Approvals,
    change: impl FnOnce(&RequestDoc) -> Result<RequestDoc, AppError>,
) -> Result<Option<RequestFile>, AppError> {
    let disk = RequestDoc {
        name: file.name.clone(),
        content: file.content()?,
    };
    let wanted = change(&disk)?;
    if wanted == disk {
        return Ok(None);
    }
    let name = model::clean_name(&wanted.name)?;
    approvals.require(&disk.content, &wanted.content)?;
    Ok(Some(file.with_content(&wanted.content)?.with_name(&name)))
}

impl Collection {
    fn update_request(
        &self,
        rel: &str,
        approvals: &Approvals,
        change: impl FnOnce(&RequestDoc) -> Result<RequestDoc, AppError>,
    ) -> Result<(), AppError> {
        if let Some(updated) = changed(&self.read_request(rel)?, approvals, change)? {
            let abs = paths::resolve(&self.requests_root(), rel)?;
            fsio::write_atomic(&abs, updated.to_yaml()?.as_bytes())?;
        }
        Ok(())
    }
}

impl Store {
    fn request_approvals(&self) -> Approvals {
        Approvals {
            scripts: self.approvals(),
            hosts: self.host_approvals(),
        }
    }

    /// Adds one request holding what `build` makes of the starter content of `kind`, so
    /// no half-made request is left when `build` fails. Returns its path.
    pub fn add_built_request(
        &mut self,
        id: &str,
        parent: &str,
        name: &str,
        kind: RequestKind,
        build: impl FnOnce(&RequestContent) -> Result<RequestContent, AppError>,
    ) -> Result<String, AppError> {
        let name = model::clean_name(name)?;
        let starter = protocol_model::new_request_file(name, kind)?;
        let file = starter.with_content(&build(&starter.content()?)?)?;
        let approvals = self.request_approvals();
        self.change(id, |c| {
            approvals.require(&RequestContent::default(), &file.content()?)?;
            c.add_request(parent, &file)
        })
    }

    /// Writes what `change` makes of the request on disk. Unlike `write_request` it does
    /// not blank literal secrets: `change` sees them, and must not add or reveal any.
    /// The name is only the display name; the path stays.
    pub fn update_request(
        &mut self,
        location: &RequestLocation,
        change: impl FnOnce(&RequestDoc) -> Result<RequestDoc, AppError>,
    ) -> Result<(), AppError> {
        match location {
            RequestLocation::Collection {
                collection_id,
                path,
            } => {
                let approvals = self.request_approvals();
                self.change(collection_id, |c| {
                    c.update_request(path, &approvals, change)
                })
            }
            RequestLocation::Scratch { .. } => Err(AppError::invalid_input(
                "Only a request in a collection can be updated this way.",
            )),
        }
    }
}
