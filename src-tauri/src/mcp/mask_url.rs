//! URL masking for [`super::mask`]: userinfo, secret query and fragment parameters, and
//! token-like path segments.

use super::mask_detect::{
    has_credential, has_userinfo, is_kept, is_sensitive, is_token_like, secret, Syntax, HIDDEN,
};

/// What may lead to a host. URL parsers skip the tabs and line breaks.
const BEFORE_HOST: [char; 5] = ['/', '\\', '\t', '\r', '\n'];

pub(super) fn query_piece(piece: &str) -> String {
    let Some((name, value)) = piece.split_once('=') else {
        return plain_segment(piece);
    };
    // Percent-decodes both sides; `&` cannot occur in a piece.
    let (decoded_name, decoded_value) = url::form_urlencoded::parse(piece.as_bytes())
        .next()
        .unwrap_or_default();
    if is_sensitive(&decoded_name) {
        format!("{name}={}", secret(value))
    } else if has_credential(&decoded_value, Syntax::Value) {
        format!("{name}={HIDDEN}")
    } else {
        piece.to_string()
    }
}

pub(super) fn query(pieces: &str) -> String {
    let shown: Vec<String> = pieces.split('&').map(query_piece).collect();
    shown.join("&")
}

/// `segment` with its percent-encoding undone.
fn decoded(segment: &str) -> String {
    let name = segment.replace('&', "%26").replace('=', "%3D");
    url::form_urlencoded::parse(name.as_bytes())
        .next()
        .map(|(name, _)| name.into_owned())
        .unwrap_or_default()
}

/// A matrix parameter, as in `/a;password=x`.
fn has_secret_parameter(segment: &str) -> bool {
    segment.split(';').any(|piece| {
        piece
            .split_once('=')
            .is_some_and(|(name, value)| is_sensitive(name) && !is_kept(value))
    })
}

fn plain_segment(segment: &str) -> String {
    let text = decoded(segment);
    if is_token_like(segment) || has_userinfo(&text) || has_secret_parameter(&text) {
        HIDDEN.to_string()
    } else {
        segment.to_string()
    }
}

/// The text of a URL cut where masking treats its parts differently.
#[derive(Debug)]
pub(super) struct Parts<'a> {
    scheme: &'a str,
    pub userinfo: Option<&'a str>,
    host: &'a str,
    pub path: &'a str,
    pub query: Option<&'a str>,
    pub fragment: Option<&'a str>,
}

/// `text` before and after the first `mark`.
fn cut(text: &str, mark: char) -> (&str, Option<&str>) {
    match text.split_once(mark) {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
    }
}

/// Where userinfo and host begin. One slash or many may lead to them, as in `https:/host`.
fn host_start(base: &str) -> usize {
    let before = base.find(['/', '\\']).unwrap_or(base.len());
    let (head, rest) = base.split_at(before);
    let slashes = rest.len() - rest.trim_start_matches(BEFORE_HOST).len();
    let after_scheme = head.trim_end_matches(BEFORE_HOST).ends_with(':');
    if after_scheme || (head.trim().is_empty() && slashes > 1) {
        before + slashes
    } else {
        0
    }
}

/// Works on the text, not a parsed URL, so `{{var}}` references survive unencoded.
pub(super) fn split(value: &str) -> Parts<'_> {
    let (rest, fragment) = cut(value, '#');
    let (base, query) = cut(rest, '?');
    let start = host_start(base);
    let (scheme, rest) = base.split_at(start);
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (userinfo, host) = match authority.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    Parts {
        scheme,
        userinfo,
        host,
        path,
        query,
        fragment,
    }
}

impl Parts<'_> {
    /// The URL with another userinfo and query, both present in it.
    pub fn with(&self, userinfo: &str, query: &str) -> String {
        let userinfo = self.userinfo.map(|_| format!("{userinfo}@"));
        let query = self.query.map(|_| format!("?{query}"));
        let fragment = self.fragment.map(|fragment| format!("#{fragment}"));
        [
            self.scheme,
            userinfo.as_deref().unwrap_or_default(),
            self.host,
            self.path,
            query.as_deref().unwrap_or_default(),
            fragment.as_deref().unwrap_or_default(),
        ]
        .concat()
    }
}

/// Hidden unless it is made of references.
pub(super) fn userinfo(value: &str) -> String {
    if value.split(':').all(is_kept) {
        value.to_string()
    } else {
        HIDDEN.to_string()
    }
}

pub(super) fn path(value: &str) -> String {
    // A second URL spans several segments.
    if has_userinfo(value) {
        return format!("/{HIDDEN}");
    }
    let segments: Vec<String> = value.split('/').map(plain_segment).collect();
    segments.join("/")
}

pub(super) fn url(value: &str) -> String {
    if is_kept(value) {
        return value.to_string();
    }
    let parts = split(value);
    let shown_path = path(parts.path);
    let shown_fragment = parts.fragment.map(query);
    Parts {
        path: &shown_path,
        fragment: shown_fragment.as_deref(),
        ..parts
    }
    .with(
        &userinfo(parts.userinfo.unwrap_or_default()),
        &query(parts.query.unwrap_or_default()),
    )
}
