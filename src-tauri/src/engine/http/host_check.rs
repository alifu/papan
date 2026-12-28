//! Refuses to send a secret where an AI assistant pointed it, until the user has approved
//! the host. The host is taken from the resolved request, right before the send.

use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

use url::Url;

use super::resolve::Resolved;
use super::send_guard::undefined_in_host;
use crate::error::{AppError, ErrorCode};
use crate::mcp::{hides_variable, holds_literal};
use crate::store::host_approvals::{parsed_url, sent_names, unreadable, WrittenHosts};
use crate::store::host_guard::{as_parsed, target};
use crate::store::types::{Auth, Body, RequestContent, RequestKind, Scripts};
use crate::vars::scopes::{Scopes, Value};
use crate::vars::template::names;
use crate::vars::types::VarSource;

/// What the user approves: scheme, host and port, and whether the certificate is checked.
fn shown(url: &Url, verify_tls: bool) -> String {
    let port = url.port().map(|port| format!(":{port}"));
    let unchecked = !verify_tls && matches!(url.scheme(), "https" | "wss");
    format!(
        "{}://{}{}{}",
        url.scheme(),
        url.host_str().unwrap_or_default(),
        port.unwrap_or_default(),
        if unchecked {
            " (certificate not checked)"
        } else {
            ""
        }
    )
}

/// Every address the request may be sent to, in a fixed order.
fn addresses(content: &RequestContent) -> [&str; 4] {
    let (auth_url, token_url) = match &content.auth {
        Auth::Oauth2 {
            auth_url,
            token_url,
            ..
        } => (auth_url.as_str(), token_url.as_str()),
        _ => ("", ""),
    };
    [&content.url, &content.subscription.url, auth_url, token_url]
}

/// What a script may have done that the request does not show.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scripted {
    /// It may have put a secret where resolution does not see it.
    pub secret: bool,
    /// It may have built the address from something the assistant wrote.
    pub address: bool,
}

type Found<'a> = (&'a str, &'a Value, VarSource);

/// Every variable that `start` resolves through, each once.
fn reached<'a>(start: Vec<&'a str>, scopes: &'a Scopes) -> Vec<Found<'a>> {
    let mut seen = BTreeSet::new();
    let mut open = start;
    let mut found = Vec::new();
    while let Some(name) = open.pop() {
        if !seen.insert(name) {
            continue;
        }
        let Some((value, source)) = scopes.lookup_with_source(name) else {
            continue;
        };
        found.push((name, value, source));
        open.extend(plain(value).map(names).unwrap_or_default());
    }
    found
}

fn plain(value: &Value) -> Option<&str> {
    value.text.as_deref().filter(|_| !value.secret)
}

/// Whether the assistant wrote a variable that `text` resolves through.
fn through_written(written: &WrittenHosts, text: &str, scopes: &Scopes) -> bool {
    reached(names(text), scopes)
        .iter()
        .any(|(name, value, _)| written.has_value(name, plain(value)))
}

/// Whether a variable not marked secret has a value that no MCP tool shows: a credential by
/// its name or value, or one from a place that the tools do not read.
fn is_unshown(&(name, value, source): &Found) -> bool {
    plain(value).is_some_and(|text| {
        !text.is_empty()
            && (value.local || source == VarSource::Global || hides_variable(name, text))
    })
}

fn sends_unshown(content: &RequestContent, scopes: &Scopes) -> bool {
    let sent = sent_names(content);
    let start = sent.iter().map(String::as_str).collect();
    reached(start, scopes).iter().any(is_unshown)
}

/// Whether a variable that the assistant wrote brings an unshown one into the request.
fn written_brings_unshown(written: &WrittenHosts, sent: &RequestContent, scopes: &Scopes) -> bool {
    let sent = sent_names(sent);
    let start = sent.iter().map(String::as_str).collect();
    reached(start, scopes).into_iter().any(|(name, value, _)| {
        plain(value).is_some_and(|text| {
            written.has_value(name, Some(text))
                && reached(names(text), scopes).iter().any(is_unshown)
        })
    })
}

/// Whether the variables hold anything that the assistant must not get: a script can read
/// them all.
pub fn holds_unshown(scopes: &Scopes) -> bool {
    scopes.layers.iter().any(|layer| {
        layer.vars.iter().any(|(name, value)| {
            let has_secret = value.secret && value.text.as_ref().is_some_and(|t| !t.is_empty());
            has_secret || is_unshown(&(name, value, layer.source))
        })
    })
}

/// Whether a script of `content` can read something the assistant wrote, and so may build an
/// address from it.
pub fn written_in_reach(written: &WrittenHosts, content: &RequestContent, scopes: &Scopes) -> bool {
    let verify = content.settings.verify_tls;
    let has_value = scopes.layers.iter().flat_map(|l| &l.vars).any(|(name, v)| {
        plain(v).is_some_and(|text| !text.is_empty() && written.has_value(name, Some(text)))
    });
    has_value
        || addresses(content).into_iter().any(|address| {
            written.has_target(target(&as_parsed(address)), verify)
                || parsed_url(address).is_some_and(|url| written.has_host(&url))
        })
}

/// Whether an address of `new` is not the one of `old`, also when only a variable in it
/// changed. Each is given with its variables.
pub fn address_changed(old: (&RequestContent, &Scopes), new: (&RequestContent, &Scopes)) -> bool {
    let text = |scopes: &Scopes, name: &str| scopes.lookup(name).and_then(|v| v.text.clone());
    let pairs = addresses(old.0).into_iter().zip(addresses(new.0));
    pairs.into_iter().any(|(before, after)| {
        let (before, after) = (as_parsed(before), as_parsed(after));
        let after = target(&after);
        target(&before) != after
            || reached(names(after), new.1)
                .iter()
                .any(|(name, ..)| text(old.1, name) != text(new.1, name))
    })
}

/// Whether a secret is typed in `content` itself. Its post-response script is not sent.
fn has_typed_secret(content: &RequestContent) -> bool {
    holds_literal(&RequestContent {
        scripts: Scripts {
            post_response: String::new(),
            ..content.scripts.clone()
        },
        ..content.clone()
    })
}

/// Whether a file the user picked is uploaded.
fn sends_file(body: &Body) -> bool {
    let is_set = |file: &Option<String>| file.as_ref().is_some_and(|path| !path.is_empty());
    match body {
        Body::Binary { file } => is_set(file),
        Body::Multipart { parts } => parts.iter().any(|part| part.enabled && is_set(&part.file)),
        _ => false,
    }
}

/// Whether the request takes a secret, or a file of the user, with it. An open WebSocket or gRPC stream gets more
/// messages later, and an OAuth token is a secret whatever the request says.
fn carries_secret(typed: &[&RequestContent], resolved: &Resolved, scopes: &Scopes) -> bool {
    let content = &resolved.content;
    !resolved.secret_values.is_empty()
        || matches!(content.kind, RequestKind::Ws | RequestKind::Grpc)
        || matches!(content.auth, Auth::Oauth2 { .. })
        || sends_file(&content.body)
        || has_typed_secret(content)
        || typed
            .iter()
            .any(|content| has_typed_secret(content) || sends_unshown(content, scopes))
}

pub fn unapproved(hosts: &[String]) -> AppError {
    AppError::new(
        ErrorCode::UnapprovedHost,
        format!(
            "Not sent. An AI assistant set or changed this address, and the request can carry \
             a secret. Approve the host first: {}.",
            hosts.join(", ")
        ),
    )
    .with_detail(hosts.join("\n"))
}

/// Refuses `resolved` when it can carry a secret to a host that the user has not approved
/// and that comes from what the assistant wrote. `typed` are the drafts it was made from:
/// the editor's, and the one after the pre-request scripts. The error's `detail` lists the
/// hosts, one a line.
pub fn check_hosts(
    written: &WrittenHosts,
    typed: &[&RequestContent],
    resolved: &Resolved,
    scopes: &Scopes,
    scripted: Scripted,
) -> Result<(), AppError> {
    if !scripted.secret && !carries_secret(typed, resolved, scopes) {
        return Ok(());
    }
    if *written == WrittenHosts::Unreadable {
        return Err(unreadable("unapproved-hosts.json"));
    }
    let verify = resolved.content.settings.verify_tls;
    let everywhere = scripted.address
        || typed
            .iter()
            .any(|content| written_brings_unshown(written, content, scopes));
    let mut waiting = Vec::new();
    for (index, address) in addresses(&resolved.content).into_iter().enumerate() {
        // The send refuses such a URL, and says what is missing.
        if index == 0 && undefined_in_host(resolved).is_some() {
            continue;
        }
        // An address that is not a URL is refused by the send itself.
        let Some(url) = parsed_url(address) else {
            continue;
        };
        let from_assistant = everywhere
            || written.has_host(&url)
            || typed.iter().any(|content| {
                let typed = as_parsed(addresses(content)[index]);
                let typed = target(&typed);
                written.has_target(typed, verify) || through_written(written, typed, scopes)
            });
        let host = resolved.redact(&shown(&url, verify));
        if from_assistant && !written.is_approved(&host) && !waiting.contains(&host) {
            waiting.push(host);
        }
    }
    if waiting.is_empty() {
        Ok(())
    } else {
        Err(unapproved(&waiting))
    }
}

/// The hosts that the `pm.sendRequest` calls of a chain were refused for.
#[derive(Debug, Default)]
pub struct Blocked(Mutex<Vec<String>>);

impl Blocked {
    /// Keeps the hosts of `error`, if it is one of [`check_hosts`].
    pub fn note(&self, error: &AppError) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(hosts_of(error));
    }

    pub fn hosts(&self) -> Vec<String> {
        let mut hosts = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        hosts.sort_unstable();
        hosts.dedup();
        hosts
    }

    pub fn error(&self) -> Option<AppError> {
        let hosts = self.hosts();
        (!hosts.is_empty()).then(|| unapproved(&hosts))
    }
}

fn hosts_of(error: &AppError) -> Vec<String> {
    match (&error.detail, error.code) {
        (Some(hosts), ErrorCode::UnapprovedHost) => hosts.lines().map(str::to_string).collect(),
        _ => Vec::new(),
    }
}
