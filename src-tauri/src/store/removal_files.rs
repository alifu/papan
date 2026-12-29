//! What an item marked for removal consists of. Only Papan's own files are ever moved:
//! a folder goes as one when it holds nothing else, otherwise those files go one by one
//! and the rest stays. Proto files count as the rest: Papan does not record which of them it
//! wrote, and they may be the project's own. Symlinks are never followed or moved.

use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{Context, SHA256};

use super::collection::{
    is_listable, is_request_name, read_folder_file, Collection, COLLECTION_FILE, MAX_DEPTH,
    REQUESTS_DIR,
};
use super::environments::{ENVIRONMENTS_DIR, ENV_SUFFIX};
use super::fsio::{self, DirEntry, EntryKind};
use super::paths::{self, FOLDER_FILE};
use super::removals::RemovalTarget;
use crate::error::AppError;
use crate::journey::disk::{JOURNEYS_DIR, SUFFIX as JOURNEY_SUFFIX};
use crate::mock::disk::{MOCKS_DIR, SUFFIX as MOCK_SUFFIX};

/// Written by macOS in any folder it shows; it does not make a folder someone else's.
const FINDER_FILE: &str = ".DS_Store";

/// Which entries of a folder are Papan's.
#[derive(Clone, Copy)]
enum Rule {
    Root,
    Requests,
    /// Files with this suffix, and no folders.
    Flat(&'static str),
}

impl Rule {
    fn owns_file(self, name: &str) -> bool {
        match self {
            Self::Root => name == COLLECTION_FILE,
            Self::Requests => name == FOLDER_FILE || is_request_name(name),
            Self::Flat(suffix) => !name.starts_with('.') && name.ends_with(suffix),
        }
    }

    fn folder(self, entry: &DirEntry) -> Option<Rule> {
        match self {
            Self::Root => match entry.name.as_str() {
                REQUESTS_DIR => Some(Self::Requests),
                ENVIRONMENTS_DIR => Some(Self::Flat(ENV_SUFFIX)),
                JOURNEYS_DIR => Some(Self::Flat(JOURNEY_SUFFIX)),
                MOCKS_DIR => Some(Self::Flat(MOCK_SUFFIX)),
                _ => None,
            },
            Self::Requests => is_listable(entry).then_some(Self::Requests),
            Self::Flat(_) => None,
        }
    }
}

#[derive(Default)]
struct Found {
    /// Papan's files.
    files: Vec<PathBuf>,
    /// What to move: whole folders where possible.
    moves: Vec<PathBuf>,
}

#[derive(Debug)]
pub(super) struct Item {
    /// Papan's files, sorted.
    pub files: Vec<PathBuf>,
    pub moves: Vec<PathBuf>,
    pub keeps_other_files: bool,
    /// Of the names and content of Papan's files.
    pub hash: String,
}

impl Item {
    pub fn requests(&self) -> u32 {
        self.count(is_request_name)
    }

    pub fn environments(&self) -> u32 {
        self.count(|name| name.ends_with(ENV_SUFFIX))
    }

    fn count(&self, is_one: impl Fn(&str) -> bool) -> u32 {
        let names = self.files.iter().filter_map(|file| file.file_name());
        let count = names.filter(|name| is_one(&name.to_string_lossy())).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}

/// Where `target` is on disk, whether or not it still exists.
pub(super) fn disk_path(collection: &Collection, target: &RemovalTarget) -> PathBuf {
    match target {
        RemovalTarget::Request { path } | RemovalTarget::Folder { path } => {
            collection.requests_root().join(path)
        }
        RemovalTarget::Environment { env } => collection
            .environments_dir()
            .join(format!("{env}{ENV_SUFFIX}")),
        RemovalTarget::Collection => collection.root.clone(),
    }
}

pub(super) fn display_name(collection: &Collection, target: &RemovalTarget) -> String {
    let file = |path: &str| paths::split_rel(path).1.to_string();
    let named = match target {
        RemovalTarget::Request { path } => collection.read_request(path).ok().map(|f| f.name),
        RemovalTarget::Folder { path } => paths::resolve(&collection.requests_root(), path)
            .and_then(|dir| read_folder_file(&dir))
            .ok()
            .and_then(|folder| folder.name),
        RemovalTarget::Environment { env } => collection.read_env(env).ok().map(|f| f.name),
        RemovalTarget::Collection => Some(collection.name.clone()),
    };
    named.unwrap_or_else(|| match target {
        RemovalTarget::Request { path } | RemovalTarget::Folder { path } => file(path),
        RemovalTarget::Environment { env } => env.clone(),
        RemovalTarget::Collection => collection.name.clone(),
    })
}

/// Whether everything under `dir` is Papan's; `found.moves` then holds only `dir`.
fn scan(dir: &Path, rule: Rule, depth: usize, found: &mut Found) -> Result<bool, AppError> {
    let (entries, mut whole) = fsio::list_dir_complete(dir)?;
    let before = found.moves.len();
    for entry in entries {
        let path = dir.join(&entry.name);
        match entry.kind {
            EntryKind::File if rule.owns_file(&entry.name) => {
                found.files.push(path.clone());
                found.moves.push(path);
            }
            EntryKind::File if entry.name == FINDER_FILE => {}
            EntryKind::Dir => match rule.folder(&entry) {
                Some(rule) if depth < MAX_DEPTH => {
                    whole &= scan(&path, rule, depth + 1, found)?;
                }
                _ => whole = false,
            },
            _ => whole = false,
        }
    }
    if whole {
        found.moves.truncate(before);
        found.moves.push(dir.to_path_buf());
    }
    Ok(whole)
}

fn hash(root: &Path, files: &mut [PathBuf]) -> Result<String, AppError> {
    files.sort();
    let mut context = Context::new(&SHA256);
    let mut add = |bytes: &[u8]| {
        context.update(&(bytes.len() as u64).to_le_bytes());
        context.update(bytes);
    };
    for file in files.iter() {
        let name = file.strip_prefix(root).unwrap_or(file);
        add(name.to_string_lossy().as_bytes());
        match fsio::read_bounded(file) {
            Ok(bytes) => add(&bytes),
            // Too large to read: its size and time still tell a change.
            Err(_) => add(format!("{:?}", fsio::file_stamp(file)).as_bytes()),
        }
    }
    let digest = context.finish();
    Ok(digest.as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

fn missing() -> AppError {
    AppError::not_found("That item does not exist.")
}

/// Finds `target` in `collection`, through the same path guards as every other operation.
pub(super) fn item(collection: &Collection, target: &RemovalTarget) -> Result<Item, AppError> {
    let mut found = Found::default();
    let mut whole = true;
    match target {
        RemovalTarget::Request { path } => {
            let (abs, kind) = collection.node_at(path)?;
            if kind != EntryKind::File || !is_request_name(paths::split_rel(path).1) {
                return Err(missing());
            }
            found.files.push(abs.clone());
            found.moves.push(abs);
        }
        RemovalTarget::Folder { path } => {
            let (abs, kind) = collection.node_at(path)?;
            if kind != EntryKind::Dir {
                return Err(missing());
            }
            whole = scan(&abs, Rule::Requests, 0, &mut found)?;
        }
        RemovalTarget::Environment { env } => {
            let abs = collection.env_path(env)?;
            if fsio::entry_kind(&abs) != Some(EntryKind::File) {
                return Err(missing());
            }
            found.files.push(abs.clone());
            found.moves.push(abs);
        }
        RemovalTarget::Collection => {
            whole = scan(&collection.root, Rule::Root, 0, &mut found)?;
        }
    }
    Ok(Item {
        hash: hash(&collection.root, &mut found.files)?,
        files: found.files,
        moves: found.moves,
        keeps_other_files: !whole,
    })
}
