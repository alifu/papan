//! Requests as the app reads and writes them, saved or scratch, with the secrets typed this
//! session.

use std::path::PathBuf;

use super::grpc_protos::copy_protos;
use super::model::RequestFile;
use super::request_emit::normalise;
use super::secrets::{redact, sends_dropped_secret};
use super::types::{
    RequestContent, RequestDoc, RequestKind, RequestLocation, ScratchItem, TreeChange,
};
use super::Store;
use crate::error::{AppError, ErrorCode};

impl Store {
    /// A collection request comes back with the secrets typed this session (plan 03 §4).
    pub fn read_request(&mut self, location: &RequestLocation) -> Result<RequestDoc, AppError> {
        let disk = self.request_file(location)?;
        Ok(RequestDoc {
            content: self.with_typed_secrets(location, disk.content()?),
            name: disk.name,
        })
    }

    /// The request as its file holds it.
    pub(super) fn request_file(&self, location: &RequestLocation) -> Result<RequestFile, AppError> {
        match location {
            RequestLocation::Scratch { id } => self.scratch.read(id),
            RequestLocation::Collection {
                collection_id,
                path,
            } => self.open_entry(collection_id)?.1.read_request(path),
        }
    }

    fn with_typed_secrets(
        &mut self,
        location: &RequestLocation,
        disk: RequestContent,
    ) -> RequestContent {
        let RequestLocation::Collection {
            collection_id,
            path,
        } = location
        else {
            return disk;
        };
        let Some(full) = self.secrets.content(location) else {
            return disk;
        };
        let context = self.send_context(collection_id, path, full);
        self.secrets.recall(location, disk, &context)
    }

    /// Refuses to send a typed secret that an outside change has just made the store drop,
    /// when the editor has not reloaded the request yet.
    pub fn check_typed_secrets(
        &mut self,
        location: &RequestLocation,
        content: &RequestContent,
    ) -> Result<(), AppError> {
        let Some(full) = self.secrets.content(location).cloned() else {
            return Ok(());
        };
        let kept = self.read_request(location)?.content;
        if !sends_dropped_secret(&full, &kept, content) {
            return Ok(());
        }
        Err(AppError::new(
            ErrorCode::Conflict,
            "The address, a script or the TLS check of this request changed outside Papan, so the \
             secret you typed was removed. Check the request, then type it again.",
        ))
    }

    pub fn write_request(
        &mut self,
        location: &RequestLocation,
        content: &RequestContent,
    ) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        let disk = self.request_file(location)?.content()?;
        self.approvals().inherit(&disk.scripts, &content.scripts)?;
        match location {
            RequestLocation::Scratch { id } => self.scratch.write(id, content),
            RequestLocation::Collection {
                collection_id,
                path,
            } => {
                let redacted = redact(content);
                self.mutate(collection_id, |c| {
                    c.write_request(path, &redacted).map(|()| None)
                })?;
                self.remember_secrets(collection_id, path, normalise(content));
                Ok(())
            }
        }
    }

    fn remember_secrets(&mut self, collection_id: &str, path: &str, full: RequestContent) {
        let context = self.send_context(collection_id, path, &full);
        let location = RequestLocation::Collection {
            collection_id: collection_id.to_string(),
            path: path.to_string(),
        };
        self.secrets.remember(&location, full, context);
    }

    /// Writes the scratch request into the collection, then removes the scratch file.
    pub fn move_scratch_to_collection(
        &mut self,
        id: &str,
        collection_id: &str,
        target_folder: &str,
    ) -> Result<TreeChange, AppError> {
        let _exclusive = self.exclusive()?;
        let file = self.scratch.read(id)?;
        let full = file.content()?;
        let redacted = file.with_content(&redact(&full))?;
        let change = self.mutate(collection_id, |c| {
            c.add_request(target_folder, &redacted).map(Some)
        })?;
        if full.kind == RequestKind::Grpc {
            // Copied only once the request is in: a failed add leaves no protos behind,
            // and a failed copy takes the request out again.
            if let Err(error) = self.copy_scratch_protos(id, collection_id) {
                if let Some(path) = &change.path {
                    let _ = self.delete_node(collection_id, path);
                }
                return Err(error);
            }
        }
        self.scratch.delete(id)?;
        if let Some(path) = &change.path {
            self.remember_secrets(collection_id, path, normalise(&full));
        }
        Ok(change)
    }

    fn copy_scratch_protos(&self, id: &str, collection_id: &str) -> Result<(), AppError> {
        let (_, collection) = self.open_entry(collection_id)?;
        copy_protos(&self.scratch.protos_dir(id)?, &collection.protos_root())?;
        Ok(())
    }

    pub fn list_scratch(&self) -> Result<Vec<ScratchItem>, AppError> {
        self.scratch.list()
    }

    pub fn create_scratch(&self, kind: RequestKind) -> Result<ScratchItem, AppError> {
        self.scratch.create(kind)
    }

    pub fn rename_scratch(&self, id: &str, name: &str) -> Result<Vec<ScratchItem>, AppError> {
        self.scratch.rename(id, name)
    }

    pub fn delete_scratch(&self, id: &str) -> Result<Vec<ScratchItem>, AppError> {
        self.scratch.delete(id)
    }

    /// The folder of the proto files of `location`: `<collection>/protos` or the scratch
    /// request's own folder. Not created; every path inside goes through `paths::resolve`.
    pub fn protos_root(&self, location: &RequestLocation) -> Result<PathBuf, AppError> {
        match location {
            RequestLocation::Scratch { id } => self.scratch.protos_dir(id),
            RequestLocation::Collection { collection_id, .. } => {
                Ok(self.open_entry(collection_id)?.1.protos_root())
            }
        }
    }

    /// The display name of the request at `location`, for history labels.
    pub fn request_name(&mut self, location: &RequestLocation) -> Option<String> {
        self.read_request(location).ok().map(|doc| doc.name)
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
