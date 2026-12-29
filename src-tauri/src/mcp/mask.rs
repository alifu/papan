//! What the MCP tools may show of a request or a variable. Literal secrets become
//! [`HIDDEN`]; `{{var}}` references stay. The desktop app and its files are not changed.

use aws_lc_rs::digest::{digest, SHA256};
use serde::Serialize;
use serde_json::Value;

use super::mask_detect::{
    has_credential, has_userinfo, is_kept, is_sensitive, is_token_like, is_url, secret, Syntax,
    HIDDEN,
};
use super::mask_json::{leaves, Leaf};
use super::mask_url::url;
use crate::store::types::{
    Auth, Body, KeyValue, Pair, Part, RequestContent, Scripts, WsFormat, WsTemplate, WsdlRef,
};

const REVISION_BYTES: usize = 16;

/// One hideable value as it is on disk and as an assistant is shown it.
#[derive(Debug)]
pub(super) struct Slot {
    /// The name that a sent value is matched by.
    pub key: String,
    /// Where it stands among others of the same name; 0 when only their order counts.
    pub place: u64,
    pub shown: String,
    pub raw: String,
}

/// The slots of a JSON text; none when it is not JSON.
pub(super) fn text_slots(value: &str) -> Vec<Slot> {
    let slot = |leaf: Leaf| Slot {
        shown: leaf.shown(),
        raw: value[leaf.range].to_string(),
        key: leaf.key,
        place: leaf.place,
    };
    let found = leaves(value).unwrap_or_default();
    found.into_iter().map(slot).collect()
}

/// Whether masking hid a part of `shown`.
pub(super) fn is_hidden(shown: &impl Serialize) -> bool {
    serde_json::to_string(shown).is_ok_and(|text| text.contains(HIDDEN))
}

/// Identifies the visible content, so a change made since it was read is noticed. Made of
/// masked values only: it gives no way to check a guessed secret.
pub(super) fn revision(disk: &RequestContent) -> String {
    hashed(&content(disk))
}

/// Like [`revision`], for the scripts of a folder or collection.
pub(super) fn scripts_revision(disk: &Scripts) -> String {
    hashed(&scripts(disk))
}

fn hashed(masked: &impl Serialize) -> String {
    let shown = serde_json::to_vec(masked).unwrap_or_default();
    let hash = digest(&SHA256, &shown);
    let bytes = &hash.as_ref()[..REVISION_BYTES];
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The value of the JSON member `key`.
pub(super) fn masked_member(key: &str, value: Value) -> Value {
    match value {
        value if !is_sensitive(key) => masked_json(value),
        Value::Null => Value::Null,
        Value::String(text) => Value::String(secret(&text)),
        _ => Value::String(HIDDEN.to_string()),
    }
}

pub(super) fn masked_json(value: Value) -> Value {
    match value {
        Value::Object(map) => map
            .into_iter()
            .map(|(key, value)| {
                let shown = masked_member(&key, value);
                (key, shown)
            })
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(items) => items.into_iter().map(masked_json).collect(),
        Value::String(text) => Value::String(plain(&text)),
        other => other,
    }
}

/// Re-written even when nothing was hidden, so a repeated key cannot smuggle a value out.
fn rewritten(json: Value) -> String {
    format!("{:#}", masked_json(json))
}

/// A value whose name says nothing: hidden only for what it holds.
pub(super) fn plain(value: &str) -> String {
    if is_kept(value) {
        return value.to_string();
    }
    match serde_json::from_str::<Value>(value) {
        Ok(json @ (Value::Object(_) | Value::Array(_))) => rewritten(json),
        _ if is_token_like(value) => HIDDEN.to_string(),
        _ => {
            let shown = if is_url(value) {
                url(value)
            } else {
                value.to_string()
            };
            if has_credential(&shown, Syntax::Value) {
                HIDDEN.to_string()
            } else {
                shown
            }
        }
    }
}

/// A body, script or message: JSON is masked by key name; anything else is withheld
/// whole when it looks as if it could carry a secret.
pub(super) fn text(value: &str) -> String {
    if is_kept(value) {
        return value.to_string();
    }
    match serde_json::from_str::<Value>(value) {
        Ok(json) => rewritten(json),
        Err(_) if is_sensitive(value) || is_token_like(value) || has_userinfo(value) => {
            HIDDEN.to_string()
        }
        Err(_) => value.to_string(),
    }
}

/// gRPC metadata with this ending is base64, so its content cannot be checked.
const BINARY_SUFFIX: &str = "-bin";

fn is_binary(name: &str) -> bool {
    name.trim().to_ascii_lowercase().ends_with(BINARY_SUFFIX)
}

/// A header, metadata entry, form field, parameter or variable.
pub fn named(name: &str, value: &str) -> String {
    if is_sensitive(name) || is_binary(name) {
        secret(value)
    } else {
        plain(value)
    }
}

/// Whether the tools show the variable `name` without its value or a part of it.
pub fn hides_variable(name: &str, value: &str) -> bool {
    named(name, value).contains(HIDDEN)
}

fn key_values(rows: &[KeyValue]) -> Vec<KeyValue> {
    let shown = |row: &KeyValue| KeyValue {
        value: named(&row.name, &row.value),
        ..row.clone()
    };
    rows.iter().map(shown).collect()
}

fn pairs(rows: &[Pair]) -> Vec<Pair> {
    let shown = |row: &Pair| Pair {
        name: row.name.clone(),
        value: named(&row.name, &row.value),
    };
    rows.iter().map(shown).collect()
}

pub(super) fn body(body: &Body) -> Body {
    match body {
        Body::Json { text: value } => Body::Json { text: text(value) },
        Body::Xml { text: value } => Body::Xml { text: text(value) },
        Body::Text { text: value } => Body::Text { text: text(value) },
        Body::Form { fields } => Body::Form {
            fields: key_values(fields),
        },
        Body::Multipart { parts } => Body::Multipart {
            parts: parts
                .iter()
                .map(|part| Part {
                    value: named(&part.name, &part.value),
                    ..part.clone()
                })
                .collect(),
        },
        Body::Graphql {
            query,
            variables,
            operation_name,
        } => Body::Graphql {
            query: text(query),
            variables: text(variables),
            operation_name: plain(operation_name),
        },
        Body::None | Body::Binary { .. } | Body::Unsupported => body.clone(),
    }
}

pub(super) fn auth(auth: &Auth) -> Auth {
    match auth {
        Auth::Basic { username, password } => Auth::Basic {
            username: plain(username),
            password: secret(password),
        },
        Auth::Bearer { token } => Auth::Bearer {
            token: secret(token),
        },
        Auth::ApiKey {
            name,
            value,
            placement,
        } => Auth::ApiKey {
            name: name.clone(),
            value: secret(value),
            placement: *placement,
        },
        Auth::Digest { username, password } => Auth::Digest {
            username: plain(username),
            password: secret(password),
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
            auth_url: url(auth_url),
            token_url: url(token_url),
            client_id: plain(client_id),
            client_secret: secret(client_secret),
            scope: scope.clone(),
            client_auth: *client_auth,
            redirect_port: *redirect_port,
        },
        Auth::None | Auth::Unsupported => auth.clone(),
    }
}

/// A protocol list such as `access_token, <value>` carries the secret in another entry,
/// so one suspicious entry hides them all.
pub(super) fn subprotocols(entries: &[String]) -> Vec<String> {
    let suspicious = entries
        .iter()
        .any(|entry| is_sensitive(entry) || is_token_like(entry));
    entries
        .iter()
        .map(|entry| {
            if suspicious {
                secret(entry)
            } else {
                entry.clone()
            }
        })
        .collect()
}

/// Binary messages are encoded, so their content cannot be checked.
pub(super) fn message(template: &WsTemplate) -> WsTemplate {
    let shown = match template.format {
        WsFormat::Binary => secret(&template.text),
        WsFormat::Text | WsFormat::Json => text(&template.text),
    };
    WsTemplate {
        text: shown,
        ..template.clone()
    }
}

pub(super) fn scripts(scripts: &Scripts) -> Scripts {
    Scripts {
        enabled: scripts.enabled,
        pre_request: text(&scripts.pre_request),
        post_response: text(&scripts.post_response),
    }
}

/// A copy of `content` that is safe to hand to an assistant.
pub fn content(content: &RequestContent) -> RequestContent {
    let mut soap = content.soap.clone();
    soap.action = url(&soap.action);
    soap.wsdl = soap.wsdl.map(|wsdl| WsdlRef {
        url: url(&wsdl.url),
        ..wsdl
    });
    let mut ws = content.ws.clone();
    ws.subprotocols = subprotocols(&ws.subprotocols);
    ws.messages = ws.messages.iter().map(message).collect();
    let mut subscription = content.subscription.clone();
    subscription.url = url(&subscription.url);
    subscription.init_payload = text(&subscription.init_payload);
    let mut grpc = content.grpc.clone();
    grpc.message = text(&grpc.message);
    // No `..content.clone()`: a new section must be considered here before it is shown.
    RequestContent {
        method: content.method.clone(),
        url: url(&content.url),
        disabled_params: pairs(&content.disabled_params),
        headers: key_values(&content.headers),
        body: body(&content.body),
        auth: auth(&content.auth),
        settings: content.settings,
        scripts: scripts(&content.scripts),
        kind: content.kind,
        soap,
        ws,
        subscription,
        grpc,
    }
}

#[cfg(test)]
#[path = "mask_tests.rs"]
pub(super) mod tests;
