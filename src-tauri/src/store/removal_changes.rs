//! What changed in an item since it was marked for removal, for the user who is asked to
//! confirm it again. The list keeps the shape of each file, not its content.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;

use super::approvals::exact_hash;
use super::{fsio, yaml};
use crate::mcp::hides_variable;

/// An item with more files than this is compared by file only, to keep the list small.
const MAX_DETAILED_FILES: usize = 200;
/// The fields whose old and new text is shown; others are only named.
const SHOWN_FIELDS: [&str; 3] = ["name", "method", "url"];
const MAX_SHOWN_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Field {
    Text(String),
    Hash(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct FileShape {
    hash: String,
    /// Empty when the file cannot be read as fields.
    fields: BTreeMap<String, Field>,
}

/// By path from the collection's folder.
pub(super) type Shape = BTreeMap<String, FileShape>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FileChange {
    Added,
    Removed,
    Edited,
}

/// One file that is not as it was when the item was marked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct RemovalChange {
    pub file: String,
    pub change: FileChange,
    /// The fields that differ, with the old and new text of a name, method or URL.
    pub details: Vec<String>,
}

fn field(name: &str, value: &Value) -> Field {
    match value {
        Value::String(text)
            if SHOWN_FIELDS.contains(&name)
                && text.chars().count() <= MAX_SHOWN_CHARS
                && !hides_variable(name, text) =>
        {
            Field::Text(text.clone())
        }
        other => Field::Hash(exact_hash(&other.to_string())),
    }
}

/// The fields of a YAML file; those of a section are named `section.field`.
fn fields(bytes: &[u8]) -> BTreeMap<String, Field> {
    let Ok(Value::Object(map)) = yaml::parse::<Value>("", bytes) else {
        return BTreeMap::new();
    };
    map.iter()
        .flat_map(|(name, value)| match value {
            Value::Object(section) => section
                .iter()
                .map(|(inner, value)| {
                    let path = format!("{name}.{inner}");
                    let field = field(&path, value);
                    (path, field)
                })
                .collect(),
            value => vec![(name.clone(), field(name, value))],
        })
        .collect()
}

pub(super) fn shape(root: &Path, files: &[PathBuf]) -> Shape {
    let detailed = files.len() <= MAX_DETAILED_FILES;
    let one = |file: &PathBuf| {
        let name = file.strip_prefix(root).unwrap_or(file);
        let shape = match fsio::read_bounded(file) {
            Ok(bytes) => FileShape {
                hash: exact_hash(&String::from_utf8_lossy(&bytes)),
                fields: if detailed {
                    fields(&bytes)
                } else {
                    BTreeMap::new()
                },
            },
            Err(_) => FileShape {
                hash: format!("{:?}", fsio::file_stamp(file)),
                fields: BTreeMap::new(),
            },
        };
        (name.to_string_lossy().replace('\\', "/"), shape)
    };
    files.iter().map(one).collect()
}

fn details(old: &FileShape, new: &FileShape) -> Vec<String> {
    if old.fields.is_empty() || new.fields.is_empty() {
        return Vec::new();
    }
    let names: BTreeSet<&String> = old.fields.keys().chain(new.fields.keys()).collect();
    names
        .into_iter()
        .filter_map(|name| match (old.fields.get(name), new.fields.get(name)) {
            (a, b) if a == b => None,
            (Some(Field::Text(a)), Some(Field::Text(b))) => Some(format!("{name}: {a} → {b}")),
            (None, _) => Some(format!("{name} (added)")),
            (_, None) => Some(format!("{name} (removed)")),
            _ => Some(name.clone()),
        })
        .collect()
}

pub(super) fn changes(old: &Shape, new: &Shape) -> Vec<RemovalChange> {
    let files: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    files
        .into_iter()
        .filter_map(|file| {
            let (change, details) = match (old.get(file), new.get(file)) {
                (Some(a), Some(b)) if a.hash == b.hash => return None,
                (Some(a), Some(b)) => (FileChange::Edited, details(a, b)),
                (None, _) => (FileChange::Added, Vec::new()),
                (_, None) => (FileChange::Removed, Vec::new()),
            };
            Some(RemovalChange {
                file: file.clone(),
                change,
                details,
            })
        })
        .collect()
}
