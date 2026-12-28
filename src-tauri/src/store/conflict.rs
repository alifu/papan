//! Saves from an editor that may be behind the disk (plan 14b step 2): `expected` is the
//! copy the editor loaded. When the disk no longer matches it, nothing is written.
//! `None` overwrites, which is the user's "Keep mine".

use super::request_emit::normalise;
use super::secrets::redact;
use super::types::{RequestContent, RequestLocation, ScriptTarget, Scripts};
use super::Store;
use crate::error::{AppError, ErrorCode};

pub(crate) fn changed_on_disk() -> AppError {
    AppError::new(
        ErrorCode::Conflict,
        "This changed on disk since you opened it.",
    )
}

/// The form both sides are compared in: literal secrets are never written by the app.
fn comparable(content: &RequestContent) -> RequestContent {
    redact(&normalise(content))
}

impl Store {
    /// Only collection requests are checked: nothing else writes scratch requests.
    pub fn write_request_if(
        &mut self,
        location: &RequestLocation,
        content: &RequestContent,
        expected: Option<&RequestContent>,
    ) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        if let (
            Some(expected),
            RequestLocation::Collection {
                collection_id,
                path,
            },
        ) = (expected, location)
        {
            let disk = self.open_entry(collection_id)?.1.read_request(path)?;
            if comparable(&disk.content()?) != comparable(expected) {
                return Err(changed_on_disk());
            }
        }
        self.write_request(location, content)
    }

    pub fn write_scripts_if(
        &mut self,
        target: &ScriptTarget,
        scripts: &Scripts,
        expected: Option<&Scripts>,
    ) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        if let Some(expected) = expected {
            if self.read_scripts(target)? != *expected {
                return Err(changed_on_disk());
            }
        }
        self.write_scripts(target, scripts)
    }
}
