//! What decides where a request goes besides its own file: the scripts above it and the
//! variables in its URLs. A secret typed this session is dropped when an outside change
//! alters it, and kept when the app itself does (security review, finding 4).

use std::collections::{BTreeMap, BTreeSet};

use super::env_model::VarTable;
use super::host_guard::targets;
use super::types::{RequestContent, RequestLocation, ScriptTarget, Scripts};
use super::Store;
use crate::engine::http::script_chains::folders_of;
use crate::error::AppError;
use crate::vars::template::names;

/// Value, enabled and secret of a variable as stored.
type Definition = (String, bool, bool);

/// `None` stands for a file that cannot be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendContext {
    scripts: Vec<Option<Scripts>>,
    /// The variables that decide the hosts, by scope. Every environment counts, not only
    /// the selected one: selecting another later must not send the secret elsewhere.
    variables: BTreeMap<String, Option<BTreeMap<String, Definition>>>,
}

type Tables = BTreeMap<String, Option<VarTable>>;

fn readable<T>(result: Result<T, AppError>) -> Option<T> {
    result
        .map_err(|error| tracing::warn!(detail = ?error.detail, "{error}"))
        .ok()
}

/// `start` and every name their values refer to, in any scope.
fn closure(start: BTreeSet<String>, tables: &Tables) -> BTreeSet<String> {
    let mut found = start.clone();
    let mut open: Vec<String> = start.into_iter().collect();
    while let Some(name) = open.pop() {
        let entries = tables.values().flatten().filter_map(|t| t.get(&name));
        for next in entries.flat_map(|entry| names(&entry.value)) {
            if found.insert(next.to_string()) {
                open.push(next.to_string());
            }
        }
    }
    found
}

fn definitions(table: &VarTable, wanted: &BTreeSet<String>) -> BTreeMap<String, Definition> {
    table
        .iter()
        .filter(|(name, _)| wanted.contains(*name))
        .map(|(name, entry)| {
            let definition = (entry.value.clone(), entry.enabled, entry.secret);
            (name.clone(), definition)
        })
        .collect()
}

impl Store {
    fn variable_tables(&self, id: &str) -> Tables {
        let stems = self.collection(id).map(|c| c.env_stems());
        let environments = stems.unwrap_or_default().into_iter().map(|env| {
            let table = readable(self.read_environment(id, &env)).map(|file| file.variables);
            (format!("environment {env}"), table)
        });
        let shared = [
            (
                "globals".to_string(),
                readable(self.globals()).map(|file| file.variables),
            ),
            (
                "collection".to_string(),
                readable(self.collection_variables(id)),
            ),
        ];
        shared.into_iter().chain(environments).collect()
    }

    pub(super) fn send_context(
        &self,
        id: &str,
        path: &str,
        content: &RequestContent,
    ) -> SendContext {
        let collection = ScriptTarget::Collection {
            collection_id: id.to_string(),
        };
        let folders = folders_of(path)
            .into_iter()
            .map(|path| ScriptTarget::Folder {
                collection_id: id.to_string(),
                path,
            });
        let in_hosts: BTreeSet<String> = targets(content)
            .iter()
            .flat_map(|target| names(target))
            .map(str::to_string)
            .collect();
        let variables = if in_hosts.is_empty() {
            BTreeMap::new()
        } else {
            let tables = self.variable_tables(id);
            let wanted = closure(in_hosts, &tables);
            tables
                .iter()
                .map(|(scope, table)| {
                    let defined = table.as_ref().map(|table| definitions(table, &wanted));
                    (scope.clone(), defined)
                })
                .filter(|(_, defined)| defined.as_ref().is_none_or(|all| !all.is_empty()))
                .collect()
        };
        SendContext {
            scripts: std::iter::once(collection)
                .chain(folders)
                .map(|target| readable(self.read_scripts(&target)))
                .collect(),
            variables,
        }
    }

    /// The context of every request with a remembered secret, in one collection or in all.
    fn session_contexts(&self, id: Option<&str>) -> Vec<(RequestLocation, SendContext)> {
        self.secrets
            .entries()
            .filter_map(|(location, content)| match location {
                RequestLocation::Collection {
                    collection_id,
                    path,
                } if id.is_none_or(|id| id == collection_id) => {
                    let context = self.send_context(collection_id, path, content);
                    Some((location.clone(), context))
                }
                _ => None,
            })
            .collect()
    }

    /// Runs a change made by the app, which keeps the typed secrets. Those that an earlier
    /// outside change affects are dropped first. Runs with the store lock held.
    pub(super) fn keeping_secrets<T>(
        &mut self,
        id: Option<&str>,
        change: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let before = self.session_contexts(id);
        self.secrets.drop_changed(&before);
        let result = change(self);
        let after = self.session_contexts(id);
        self.secrets.accept(after);
        result
    }
}
