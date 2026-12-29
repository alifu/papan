//! Literal secrets of collection requests are kept in memory only (plan 03 §4).
//!
//! A collection file gets [`redact`]`(content)`; the full content is remembered for the
//! session and its secrets are put back into what is read, as long as an outside edit left
//! their place blank, the request still goes to the same hosts, and neither its scripts in
//! scope nor its TLS check changed.

use std::collections::HashMap;
use std::mem::discriminant;

use super::host_guard::same_hosts;
use super::send_context::SendContext;
use super::types::{Auth, KeyValue, RequestContent, RequestLocation};
use crate::logging::redact::is_sensitive_header;
use crate::vars::template::is_single_reference;

/// Scheme words allowed before a reference in a sensitive header (plan 04 §4.5).
const HEADER_SCHEMES: [&str; 3] = ["bearer ", "basic ", "token "];

/// Whether `value` is exactly one `{{name}}` reference (surrounding spaces allowed).
fn is_variable(value: &str) -> bool {
    is_single_reference(value.trim())
}

/// A sensitive header value kept on disk: one reference, optionally preceded by exactly
/// `Bearer `, `Basic ` or `Token ` (any case).
pub(crate) fn is_header_reference(value: &str) -> bool {
    let trimmed = value.trim();
    let after_scheme = HEADER_SCHEMES.iter().find_map(|scheme| {
        let head = trimmed.get(..scheme.len())?;
        head.eq_ignore_ascii_case(scheme)
            .then(|| &trimmed[scheme.len()..])
    });
    is_variable(trimmed) || after_scheme.is_some_and(is_single_reference)
}

/// A value that is entirely a `{{var}}` reference is not a secret and is kept; any other
/// value is blanked.
fn blank(value: &str) -> String {
    if is_variable(value) {
        value.to_string()
    } else {
        String::new()
    }
}

fn redact_header(header: &KeyValue) -> KeyValue {
    if is_sensitive_header(&header.name) && !is_header_reference(&header.value) {
        KeyValue {
            value: String::new(),
            ..header.clone()
        }
    } else {
        header.clone()
    }
}

/// `auth` with its secret field, if it has one, replaced by `change(secret)`.
fn map_secret(auth: &Auth, change: impl FnOnce(&str) -> String) -> Auth {
    match auth {
        Auth::Basic { username, password } => Auth::Basic {
            username: username.clone(),
            password: change(password),
        },
        Auth::Bearer { token } => Auth::Bearer {
            token: change(token),
        },
        Auth::ApiKey {
            name,
            value,
            placement,
        } => Auth::ApiKey {
            name: name.clone(),
            value: change(value),
            placement: *placement,
        },
        Auth::Digest { username, password } => Auth::Digest {
            username: username.clone(),
            password: change(password),
        },
        Auth::Oauth2 {
            grant,
            auth_url,
            token_url,
            client_id,
            client_secret,
            scope,
            client_auth,
            redirect_port,
        } => Auth::Oauth2 {
            grant: *grant,
            auth_url: auth_url.clone(),
            token_url: token_url.clone(),
            client_id: client_id.clone(),
            client_secret: change(client_secret),
            scope: scope.clone(),
            client_auth: *client_auth,
            redirect_port: *redirect_port,
        },
        Auth::None | Auth::Unsupported => auth.clone(),
    }
}

fn redact_auth(auth: &Auth) -> Auth {
    map_secret(auth, blank)
}

fn auth_secret(auth: &Auth) -> Option<&str> {
    match auth {
        Auth::Basic { password, .. } | Auth::Digest { password, .. } => Some(password),
        Auth::Bearer { token } => Some(token),
        Auth::ApiKey { value, .. } => Some(value),
        Auth::Oauth2 { client_secret, .. } => Some(client_secret),
        Auth::None | Auth::Unsupported => None,
    }
}

/// A copy with every literal secret (password, token, API key, sensitive header value)
/// set to `""`.
pub fn redact(content: &RequestContent) -> RequestContent {
    RequestContent {
        headers: content.headers.iter().map(redact_header).collect(),
        auth: redact_auth(&content.auth),
        ..content.clone()
    }
}

/// `disk` with its blank secret taken from `full` when both have the same auth type.
fn restore_auth(full: &Auth, disk: &Auth) -> Auth {
    match (auth_secret(full), auth_secret(disk)) {
        (Some(secret), Some(""))
            if discriminant(full) == discriminant(disk) && !is_variable(secret) =>
        {
            map_secret(disk, |_| secret.to_string())
        }
        _ => disk.clone(),
    }
}

/// The values of the headers called `name` that are blank once redacted, in order.
fn blanked_values<'a>(headers: &'a [KeyValue], name: &str) -> Vec<&'a str> {
    headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case(name) && redact_header(h).value.is_empty())
        .map(|h| h.value.as_str())
        .collect()
}

/// `disk` with its blank sensitive headers taken from the ones of the same name in `full`.
/// When a name repeats, its rows are matched in order, and only if none came or went.
fn restore_headers(full: &[KeyValue], disk: &[KeyValue]) -> Vec<KeyValue> {
    let restored = |(index, header): (usize, &KeyValue)| {
        if !is_sensitive_header(&header.name) || !header.value.is_empty() {
            return header.clone();
        }
        let secrets = blanked_values(full, &header.name);
        if secrets.len() != blanked_values(disk, &header.name).len() {
            return header.clone();
        }
        let position = blanked_values(&disk[..index], &header.name).len();
        KeyValue {
            value: secrets[position].to_string(),
            ..header.clone()
        }
    };
    disk.iter().enumerate().map(restored).collect()
}

fn restore(full: &RequestContent, disk: &RequestContent) -> RequestContent {
    RequestContent {
        headers: restore_headers(&full.headers, &disk.headers),
        auth: restore_auth(&full.auth, &disk.auth),
        ..disk.clone()
    }
}

/// `restored` without the literals that `disk` itself holds: those were not typed in the
/// app, so removing them from the file must remove them for good.
fn without_disk_secrets(restored: &RequestContent, disk: &RequestContent) -> RequestContent {
    let headers = restored.headers.iter().zip(&disk.headers);
    RequestContent {
        headers: headers
            .map(|(row, on_disk)| {
                if on_disk.value.is_empty() {
                    row.clone()
                } else {
                    redact_header(row)
                }
            })
            .collect(),
        auth: match auth_secret(&disk.auth) {
            Some("") => restored.auth.clone(),
            _ => redact_auth(&restored.auth),
        },
        ..restored.clone()
    }
}

/// The literal secrets of `content`.
fn literals(content: &RequestContent) -> Vec<&str> {
    let headers = content.headers.iter().filter(|h| redact_header(h) != **h);
    let auth = auth_secret(&content.auth).filter(|secret| !is_variable(secret));
    headers
        .map(|header| header.value.as_str())
        .chain(auth)
        .filter(|secret| !secret.is_empty())
        .collect()
}

/// Whether `sent` holds a secret of `full` that is no longer in `kept`.
pub(super) fn sends_dropped_secret(
    full: &RequestContent,
    kept: &RequestContent,
    sent: &RequestContent,
) -> bool {
    let (kept, sent) = (literals(kept), literals(sent));
    literals(full)
        .iter()
        .any(|secret| !kept.contains(secret) && sent.contains(secret))
}

#[derive(Debug)]
struct Remembered {
    content: RequestContent,
    context: SendContext,
}

/// The full content of collection requests written in this session, by location.
#[derive(Debug, Default)]
pub struct SessionSecrets {
    remembered: HashMap<RequestLocation, Remembered>,
}

impl SessionSecrets {
    /// Remembers `full` (as written, normalised) when it holds a secret; forgets otherwise.
    pub fn remember(
        &mut self,
        location: &RequestLocation,
        full: RequestContent,
        context: SendContext,
    ) {
        if redact(&full) == full {
            self.remembered.remove(location);
        } else {
            let content = full;
            self.remembered
                .insert(location.clone(), Remembered { content, context });
        }
    }

    pub fn content(&self, location: &RequestLocation) -> Option<&RequestContent> {
        self.remembered.get(location).map(|held| &held.content)
    }

    pub fn entries(&self) -> impl Iterator<Item = (&RequestLocation, &RequestContent)> {
        self.remembered
            .iter()
            .map(|(location, held)| (location, &held.content))
    }

    /// Forgets the secrets of each location whose context is no longer the remembered one.
    pub fn drop_changed(&mut self, current: &[(RequestLocation, SendContext)]) {
        for (location, context) in current {
            if self
                .remembered
                .get(location)
                .is_some_and(|held| held.context != *context)
            {
                self.remembered.remove(location);
            }
        }
    }

    /// Takes over contexts that the app itself changed.
    pub fn accept(&mut self, current: Vec<(RequestLocation, SendContext)>) {
        for (location, context) in current {
            if let Some(held) = self.remembered.get_mut(&location) {
                held.context = context;
            }
        }
    }

    /// `disk` with the remembered secrets put back where it is blank. A secret whose place
    /// is gone is forgotten, and so are all of them once the request goes to another host,
    /// runs other scripts or checks TLS differently.
    pub fn recall(
        &mut self,
        location: &RequestLocation,
        disk: RequestContent,
        context: &SendContext,
    ) -> RequestContent {
        let Some(held) = self.remembered.remove(location) else {
            return disk;
        };
        let full = held.content;
        let unchanged = held.context == *context
            && same_hosts(&full, &disk)
            && full.scripts == disk.scripts
            && full.settings.verify_tls == disk.settings.verify_tls;
        if !unchanged {
            return disk;
        }
        let restored = restore(&full, &disk);
        self.remember(
            location,
            without_disk_secrets(&restored, &disk),
            held.context,
        );
        restored
    }
}

#[cfg(test)]
#[path = "secrets_tests.rs"]
mod tests;
