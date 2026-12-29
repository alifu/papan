//! `<app data>/unapproved-scripts.json`: scripts an AI assistant wrote over MCP that the
//! user has not approved yet. They do not run on Send or in a journey.
//!
//! A script is listed by the hash of its text, not by where it is, so moving, renaming or
//! copying it does not make it run. The list ignores whitespace, but an approval is for the
//! exact text: a line break can turn a comment into code. Every MCP change withdraws the
//! approval of the new text. The MCP tools can only do that and add to the list; approving
//! is an app command.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use specta::Type;

use super::conflict::changed_on_disk;
use super::types::{RequestLocation, ScriptTarget, Scripts};
use super::{fsio, Store};
use crate::error::{AppError, ErrorCode};
use crate::script::ScriptPhase;

const APPROVALS_FILE: &str = "unapproved-scripts.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalsFile {
    /// Every script an assistant wrote, by [`hash`].
    unapproved: BTreeSet<String>,
    /// The texts among them that the user approved, by [`exact_hash`].
    #[serde(default)]
    approved: BTreeSet<String>,
}

impl ApprovalsFile {
    fn blocks(&self, text: &str) -> bool {
        self.unapproved.contains(&hash(text)) && !self.approved.contains(&exact_hash(text))
    }
}

/// Where a script is edited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ScriptOwner {
    Request { location: RequestLocation },
    Shared { target: ScriptTarget },
}

/// Which saved scripts of an owner wait for approval.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Type)]
pub struct UnapprovedScripts {
    pub pre_request: bool,
    pub post_response: bool,
}

/// Whitespace is left out: YAML, Git and editors may change it, and that must not turn an
/// unapproved script into an unknown one.
fn hash(text: &str) -> String {
    let code: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{feff}')
        .collect();
    exact_hash(&code)
}

pub(super) fn exact_hash(text: &str) -> String {
    digest(&SHA256, text.as_bytes())
        .as_ref()
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Whether approvals treat both as one script.
pub(crate) fn same_script(a: &str, b: &str) -> bool {
    hash(a) == hash(b)
}

fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Each phase of `old` next to the same phase of `new`.
fn phases<'a>(old: &'a Scripts, new: &'a Scripts) -> [(&'a str, &'a str); 2] {
    [
        (&old.pre_request, &new.pre_request),
        (&old.post_response, &new.post_response),
    ]
}

/// What the file said when it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unapproved {
    Listed(ApprovalsFile),
    /// Any script may be unapproved, so none may run.
    Unreadable,
}

impl Unapproved {
    pub fn blocks(&self, text: &str) -> bool {
        match self {
            _ if is_blank(text) => false,
            Self::Listed(file) => file.blocks(text),
            Self::Unreadable => true,
        }
    }

    fn of(&self, scripts: &Scripts) -> UnapprovedScripts {
        UnapprovedScripts {
            pre_request: self.blocks(&scripts.pre_request),
            post_response: self.blocks(&scripts.post_response),
        }
    }
}

/// The file. Nothing is cached: the MCP server is another process. Changes run with the
/// store lock held.
#[derive(Debug, Clone)]
pub struct ScriptApprovals {
    path: PathBuf,
}

impl ScriptApprovals {
    pub fn new(app_data: &Path) -> Self {
        Self {
            path: app_data.join(APPROVALS_FILE),
        }
    }

    fn read(&self) -> Result<ApprovalsFile, AppError> {
        if fsio::is_missing(&self.path) {
            return Ok(ApprovalsFile::default());
        }
        let unreadable = |detail: String| {
            AppError::new(
                ErrorCode::Io,
                format!(
                    "Papan cannot read which scripts are approved, so no scripts run. Restore {}.",
                    self.path.display()
                ),
            )
            .with_detail(detail)
        };
        let bytes = fsio::read_bounded(&self.path).map_err(|e| unreadable(e.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|source| unreadable(source.to_string()))
    }

    /// Read this after the scripts themselves: a new script is listed before it is saved.
    pub fn load(&self) -> Unapproved {
        self.read().map_or_else(
            |error| {
                tracing::warn!(detail = ?error.detail, "{error}");
                Unapproved::Unreadable
            },
            Unapproved::Listed,
        )
    }

    fn save(&self, file: &ApprovalsFile) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(file).map_err(|source| {
            AppError::internal("Could not save script approvals.").with_detail(source.to_string())
        })?;
        fsio::write_atomic(&self.path, &bytes).map(|_| ())
    }

    fn add<'a>(&self, texts: impl Iterator<Item = &'a str>) -> Result<(), AppError> {
        let texts: Vec<&str> = texts.filter(|text| !is_blank(text)).collect();
        let known = self.read()?;
        if texts.iter().all(|text| known.blocks(text)) {
            return Ok(());
        }
        let listed: BTreeSet<String> = texts.iter().map(|text| hash(text)).collect();
        let withdrawn: BTreeSet<String> = texts.iter().map(|text| exact_hash(text)).collect();
        self.save(&ApprovalsFile {
            unapproved: known.unapproved.union(&listed).cloned().collect(),
            approved: known.approved.difference(&withdrawn).cloned().collect(),
        })
    }

    /// Lists every script of `new` that differs from `old`. Call it before saving `new`.
    pub(super) fn require(&self, old: &Scripts, new: &Scripts) -> Result<(), AppError> {
        let changed = phases(old, new).into_iter().filter(|(old, new)| old != new);
        self.add(changed.map(|(_, new)| new))
    }

    /// The user's edit of an unapproved script stays unapproved: the rest of its text is
    /// still the assistant's.
    pub(super) fn inherit(&self, old: &Scripts, new: &Scripts) -> Result<(), AppError> {
        let Unapproved::Listed(known) = self.load() else {
            // Nothing runs until the file is restored; saving an edit must still work.
            return Ok(());
        };
        let edited = phases(old, new)
            .into_iter()
            .filter(|(old, _)| !is_blank(old) && known.blocks(old));
        self.add(edited.map(|(_, new)| new))
    }

    fn approve(&self, text: &str) -> Result<(), AppError> {
        let known = self.read()?;
        if !known.blocks(text) {
            return Ok(());
        }
        let approved = known.approved.into_iter().chain([exact_hash(text)]);
        self.save(&ApprovalsFile {
            unapproved: known.unapproved,
            approved: approved.collect(),
        })
    }
}

impl Store {
    pub fn approvals(&self) -> ScriptApprovals {
        ScriptApprovals::new(self.app_data())
    }

    fn saved_scripts(&self, owner: &ScriptOwner) -> Result<Scripts, AppError> {
        match owner {
            ScriptOwner::Request { location } => {
                Ok(self.request_file(location)?.content()?.scripts)
            }
            ScriptOwner::Shared { target } => self.read_scripts(target),
        }
    }

    /// Which scripts in the file at `location` are unapproved. A file that is gone has none;
    /// one that cannot be read may have any.
    pub fn unapproved_in_file(
        &self,
        location: &RequestLocation,
        unapproved: &Unapproved,
    ) -> UnapprovedScripts {
        match self.request_file(location).and_then(|file| file.content()) {
            Ok(content) => unapproved.of(&content.scripts),
            Err(error) if error.code == ErrorCode::NotFound => UnapprovedScripts::default(),
            Err(_) => UnapprovedScripts {
                pre_request: true,
                post_response: true,
            },
        }
    }

    pub fn unapproved_scripts(&self, owner: &ScriptOwner) -> Result<UnapprovedScripts, AppError> {
        let saved = self.saved_scripts(owner)?;
        Ok(self.approvals().load().of(&saved))
    }

    /// Lets the saved script of `phase` run. Refused unless it is `reviewed`, the text the
    /// user looked at.
    pub fn approve_script(
        &mut self,
        owner: &ScriptOwner,
        phase: ScriptPhase,
        reviewed: &str,
    ) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        let saved = self.saved_scripts(owner)?;
        let text = match phase {
            ScriptPhase::PreRequest => saved.pre_request,
            ScriptPhase::PostResponse => saved.post_response,
        };
        if text != reviewed {
            return Err(changed_on_disk());
        }
        self.approvals().approve(&text)
    }
}

#[cfg(test)]
#[path = "approvals_tests.rs"]
mod tests;
