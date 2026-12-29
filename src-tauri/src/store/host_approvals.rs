//! `<app data>/unapproved-hosts.json`: the addresses and variable values an AI assistant
//! wrote over MCP. A request that carries a secret and goes where one of them leads is not
//! sent until the user approves the host (`engine/http/host_check.rs`).
//!
//! What was written is listed by its hash, not by where it is, so moving or copying a
//! request changes nothing. Listing the text instead of the host it led to at the time also
//! covers hosts that change with an environment, a dynamic variable or a script. The MCP
//! tools can only add to the list; approving is an app command.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

use super::approvals::exact_hash;
use super::env_model::{VarEntry, VarTable};
use super::host_guard::{as_parsed, target, targets};
use super::types::{Auth, RequestContent};
use super::{fsio, Store};
use crate::engine::http::resolve::resolve_content;
use crate::error::{AppError, ErrorCode};
use crate::mcp::hides_variable;
use crate::vars::dynamic::Dynamics;
use crate::vars::local::{self, Values};
use crate::vars::scopes::Scopes;
use crate::vars::template::names;

const HOSTS_FILE: &str = "unapproved-hosts.json";
/// Stands for the value of a secret variable, which the assistant never knows.
const SECRET_VALUE: &str = "<secret>";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostsFile {
    /// Every address and value an assistant wrote, by the `*_key` functions.
    written: BTreeSet<String>,
    /// The hosts the user approved, as shown to them.
    #[serde(default)]
    approved: BTreeSet<String>,
}

/// What the file said when it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrittenHosts {
    Listed(HostsFile),
    /// Any address may be the assistant's, so no secret may be sent.
    Unreadable,
}

impl WrittenHosts {
    fn has(&self, key: &str) -> bool {
        match self {
            Self::Listed(file) => file.written.contains(key),
            Self::Unreadable => true,
        }
    }

    pub fn has_target(&self, target: &str, verify_tls: bool) -> bool {
        self.has(&target_key(target, verify_tls))
    }

    pub fn has_value(&self, name: &str, value: Option<&str>) -> bool {
        self.has(&value_key(name, value.unwrap_or(SECRET_VALUE)))
    }

    /// Whether the assistant wrote the host of `url`, with its port or without one.
    pub fn has_host(&self, url: &Url) -> bool {
        let host = url.host_str().unwrap_or_default();
        let port = url.port_or_known_default();
        self.has(&host_key(host, None)) || self.has(&host_key(host, port))
    }

    pub fn is_approved(&self, host: &str) -> bool {
        match self {
            Self::Listed(file) => file.approved.contains(host),
            Self::Unreadable => false,
        }
    }
}

/// `text` as a web address, `http://` assumed as for a send.
pub fn parsed_url(text: &str) -> Option<Url> {
    let text = as_parsed(text);
    let is_web = |url: &Url| {
        matches!(url.scheme(), "http" | "https" | "ws" | "wss")
            && url.host_str().is_some_and(|host| !host.is_empty())
    };
    Url::parse(&text)
        .ok()
        .filter(is_web)
        .or_else(|| Url::parse(&format!("http://{text}")).ok())
        .filter(is_web)
}

fn key(kind: &str, text: &str) -> String {
    exact_hash(&format!("{kind}\n{}", as_parsed(text).to_lowercase()))
}

fn target_key(target: &str, verify_tls: bool) -> String {
    let kind = if verify_tls { "target" } else { "unchecked" };
    key(kind, target)
}

/// By value alone, because a script may pass it on under another name. An empty value says
/// nothing without its name.
fn value_key(name: &str, value: &str) -> String {
    if value.trim().is_empty() || value == SECRET_VALUE {
        return key("variable", &format!("{name}={value}"));
    }
    key("value", value)
}

fn host_key(host: &str, port: Option<u16>) -> String {
    let port = port.map(|port| format!(":{port}")).unwrap_or_default();
    key("host", &format!("{}{port}", host.trim_end_matches('.')))
}

/// The host in `text`, for a script that builds an address from it. Variables after the
/// host do not matter.
fn key_of_host(text: &str) -> Option<String> {
    let text = as_parsed(text);
    let text = target(&text);
    if !names(text).is_empty() {
        return None;
    }
    let url = parsed_url(text)?;
    Some(host_key(url.host_str()?, url.port()))
}

struct NoValues;

impl Dynamics for NoValues {
    fn value(&self, _: &str) -> Option<String> {
        None
    }
}

/// The variables that `content` names in what it sends.
pub(crate) fn sent_names(content: &RequestContent) -> BTreeSet<String> {
    // Without any scope, every variable that is sent is unresolved.
    let resolved = resolve_content(content, &Scopes::default(), &NoValues);
    resolved.unresolved.into_iter().collect()
}

/// Whether `new` sends a variable or an OAuth token that `old` did not.
fn sends_more(old: &RequestContent, new: &RequestContent) -> bool {
    let oauth = |content: &RequestContent| matches!(content.auth, Auth::Oauth2 { .. });
    !sent_names(new).is_subset(&sent_names(old)) || (oauth(new) && !oauth(old))
}

/// The addresses of `new` that `old` did not send the same things to. A new one is listed
/// with and without the TLS check, so that switching the check does not release it.
fn request_keys(old: &RequestContent, new: &RequestContent) -> BTreeSet<String> {
    let sends_more = sends_more(old, new);
    let (was_verified, verify) = (old.settings.verify_tls, new.settings.verify_tls);
    let known: BTreeSet<String> = targets(old)
        .iter()
        .map(|target| target_key(target, was_verified))
        .collect();
    let keys_of = |target: String| {
        let is_new = sends_more || !known.contains(&target_key(&target, was_verified));
        let checks = match (is_new, verify == was_verified) {
            (true, _) => vec![true, false],
            (false, false) => vec![verify],
            (false, true) => return Vec::new(),
        };
        let keys = checks.into_iter().map(|check| target_key(&target, check));
        keys.chain(key_of_host(&target)).collect()
    };
    let all = targets(new).into_iter().filter(|t| !t.is_empty());
    all.flat_map(keys_of).collect()
}

fn entry_keys(name: &str, entry: &VarEntry, current: Option<&Values>) -> Vec<String> {
    if entry.secret {
        return vec![value_key(name, SECRET_VALUE)];
    }
    let shown = current.and_then(|values| values.get(name));
    std::iter::once(&entry.value)
        .chain(shown)
        .flat_map(|value| std::iter::once(value_key(name, value)).chain(key_of_host(value)))
        .collect()
}

/// A table of variables and the user's local values for it.
type Layer<'a> = (&'a VarTable, Option<&'a Values>);

/// What the changed variables of `new` may resolve to. A disabled one uncovers the variable
/// of the same name in a `lower` scope.
fn variable_keys(old: &VarTable, new: Layer, lower: &[Layer]) -> BTreeSet<String> {
    let (table, current) = new;
    let changed = table.iter().filter(|(name, entry)| {
        old.get(*name).is_none_or(|old| {
            (&old.value, old.enabled, old.secret) != (&entry.value, entry.enabled, entry.secret)
        })
    });
    changed
        .flat_map(|(name, entry)| {
            if entry.enabled {
                // The user's local value is news only when the variable was off until now.
                let was_on = old.get(name).is_some_and(|old| old.enabled);
                return entry_keys(name, entry, current.filter(|_| !was_on));
            }
            lower
                .iter()
                .filter_map(|(table, current)| Some((table.get(name)?, *current)))
                .filter(|(entry, _)| entry.enabled)
                .flat_map(|(entry, current)| entry_keys(name, entry, current))
                .collect()
        })
        .collect()
}

/// What a script made of a value the assistant wrote, when it can be a host or a part of
/// one. A URL counts by its host, so that a list of pages adds one entry.
fn built_keys(name: &str, value: &str) -> Vec<String> {
    let is_url = value.contains("://");
    let is_name = value.contains('.') && !value.contains(char::is_whitespace);
    if hides_variable(name, value) || !(is_url || is_name) {
        return Vec::new();
    }
    let by_value = (!is_url).then(|| value_key(name, value));
    key_of_host(value).into_iter().chain(by_value).collect()
}

/// The file. Nothing is cached: the MCP server is another process. Changes run with the
/// store lock held.
#[derive(Debug, Clone)]
pub struct HostApprovals {
    path: PathBuf,
}

impl HostApprovals {
    pub fn new(app_data: &Path) -> Self {
        Self {
            path: app_data.join(HOSTS_FILE),
        }
    }

    fn read(&self) -> Result<HostsFile, AppError> {
        if fsio::is_missing(&self.path) {
            return Ok(HostsFile::default());
        }
        let bytes = fsio::read_bounded(&self.path).map_err(|e| unreadable(e.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|source| unreadable(source.to_string()))
    }

    /// Read this after the request and its variables: an address is listed before it is saved.
    pub fn load(&self) -> WrittenHosts {
        self.read().map_or_else(
            |error| {
                tracing::warn!(detail = ?error.detail, "{error}");
                WrittenHosts::Unreadable
            },
            WrittenHosts::Listed,
        )
    }

    fn save(&self, file: &HostsFile) -> Result<(), AppError> {
        let bytes = serde_json::to_vec_pretty(file).map_err(|source| {
            AppError::internal("Could not save host approvals.").with_detail(source.to_string())
        })?;
        fsio::write_atomic(&self.path, &bytes).map(|_| ())
    }

    fn add(&self, keys: &BTreeSet<String>) -> Result<(), AppError> {
        let known = self.read()?;
        if keys.is_subset(&known.written) {
            return Ok(());
        }
        self.save(&HostsFile {
            written: known.written.union(keys).cloned().collect(),
            ..known
        })
    }

    /// Lists the addresses that an MCP change of `old` to `new` adds. Call it before saving.
    pub fn require(&self, old: &RequestContent, new: &RequestContent) -> Result<(), AppError> {
        self.add(&request_keys(old, new))
    }
}

pub fn unreadable(detail: impl Into<String>) -> AppError {
    AppError::new(
        ErrorCode::Io,
        format!(
            "Papan cannot read which hosts are approved, so nothing that uses a secret is sent. \
             Restore {HOSTS_FILE} in Papan's app data."
        ),
    )
    .with_detail(detail)
}

impl Store {
    pub fn host_approvals(&self) -> HostApprovals {
        HostApprovals::new(self.app_data())
    }

    /// Lists what an MCP change to `new` makes the variables of `env`, or of the collection,
    /// resolve to; `None` for `old` is a new environment. Call it before saving `new`.
    pub(crate) fn list_written_variables(
        &self,
        id: &str,
        env: Option<&str>,
        old: Option<&VarTable>,
        new: &VarTable,
    ) -> Result<(), AppError> {
        let none = VarTable::new();
        let globals = self.globals()?.variables;
        let collection = self.collection_variables(id)?;
        let local = local::load(self.app_data(), id)?.current;
        let old_table = old.unwrap_or(&none);
        let keys = match (env, old) {
            (None, Some(_)) => variable_keys(
                old_table,
                (new, Some(&local.collection)),
                &[(&globals, None)],
            ),
            _ => variable_keys(
                old_table,
                (new, env.and_then(|env| local.environments.get(env))),
                &[(&globals, None), (&collection, Some(&local.collection))],
            ),
        };
        self.host_approvals().add(&keys)
    }

    /// Lists the variables that a script may have built from what an assistant wrote. Call it
    /// before saving them.
    pub(crate) fn list_built_variables<'a>(
        &self,
        variables: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> Result<(), AppError> {
        let built = variables.flat_map(|(name, value)| built_keys(name, value));
        let keys: BTreeSet<String> = built.collect();
        if keys.is_empty() {
            return Ok(());
        }
        let _exclusive = self.exclusive()?;
        self.host_approvals().add(&keys)
    }

    /// The user's decision to let requests with secrets go to `hosts`, as shown to them.
    pub fn approve_hosts(&self, hosts: &[String]) -> Result<(), AppError> {
        let _exclusive = self.exclusive()?;
        let approvals = self.host_approvals();
        let known = approvals.read()?;
        approvals.save(&HostsFile {
            approved: known.approved.into_iter().chain(hosts.to_vec()).collect(),
            ..known
        })
    }
}
