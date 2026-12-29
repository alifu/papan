//! What counts as a secret, for [`super::mask`] and [`super::mask_url`].

use std::sync::LazyLock;

use regex::Regex;

use crate::store::secrets::is_header_reference;
use crate::vars::template::{tokens, Segment};

pub const HIDDEN: &str = "<hidden>";

/// A name containing one of these (any case) holds a secret.
const SENSITIVE_WORDS: [&str; 12] = [
    "token",
    "key",
    "secret",
    "password",
    "auth",
    "cookie",
    "session",
    "credential",
    "signature",
    // Not in the PRD list: other usual names of a password field.
    "passwd",
    "pwd",
    "passphrase",
];
/// Whole words (any case) that contain a sensitive word but never name a secret. Only an
/// exact word counts: `authorization` and `auth_token` still match.
const ORDINARY_WORDS: [&str; 12] = [
    "author",
    "authors",
    "keyword",
    "keywords",
    "max_tokens",
    "max-tokens",
    "maxtokens",
    "prompt_tokens",
    "completion_tokens",
    "total_tokens",
    "input_tokens",
    "output_tokens",
];
/// Shorter words after `Bearer` are taken for prose.
const MIN_BEARER_CHARS: usize = 8;

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// `text` with every ordinary word filled with `x`, so it no longer matches.
fn without_ordinary_words(text: &str) -> String {
    text.split_inclusive(|c| !is_word_char(c))
        .map(|piece| {
            let word = piece.trim_end_matches(|c| !is_word_char(c));
            if ORDINARY_WORDS.iter().any(|w| word.eq_ignore_ascii_case(w)) {
                "x".repeat(word.len()) + &piece[word.len()..]
            } else {
                piece.to_string()
            }
        })
        .collect()
}

pub(super) fn is_sensitive(text: &str) -> bool {
    let lower = without_ordinary_words(text).to_lowercase();
    SENSITIVE_WORDS.iter().any(|word| lower.contains(word))
}

/// Empty, `{{var}}`, or a scheme word and one reference: nothing literal to hide.
pub(super) fn is_kept(value: &str) -> bool {
    value.is_empty() || is_header_reference(value)
}

pub(super) fn secret(value: &str) -> String {
    if is_kept(value) {
        value.to_string()
    } else {
        HIDDEN.to_string()
    }
}

fn has_bearer(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.match_indices("bearer").any(|(at, word)| {
        let rest = &lower[at + word.len()..];
        let literal = rest.trim_start();
        let length = literal
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || "._~+/=-".contains(*c))
            .count();
        literal.len() < rest.len() && length >= MIN_BEARER_CHARS
    })
}

fn has_jwt(text: &str) -> bool {
    text.match_indices("eyJ").any(|(at, _)| {
        let run: String = text[at..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || "_-.".contains(*c))
            .collect();
        run.split('.').count() >= 3
    })
}

/// Stripe, OpenAI and Anthropic, GitHub, GitLab, Slack and AWS keys.
static KEY_PREFIXES: LazyLock<Regex> = LazyLock::new(|| {
    constant_regex(concat!(
        r"[rs]k_(?:live|test)_[A-Za-z0-9]{8,}|(?:^|[^A-Za-z0-9])sk-[A-Za-z0-9_-]{16,}",
        r"|gh[oprsu]_[A-Za-z0-9]{16,}|github_pat_[A-Za-z0-9_]{16,}|glpat-[A-Za-z0-9_-]{16,}",
        r"|xox[abeprs]-[A-Za-z0-9-]{10,}|A[KS]IA[A-Z0-9]{16}",
    ))
});

pub(super) fn is_token_like(text: &str) -> bool {
    has_bearer(text) || has_jwt(text) || KEY_PREFIXES.is_match(&with_marked_references(text))
}

fn constant_regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a constant pattern")
}

/// Stands for a `{{var}}`; an invisible character that `\w` matches.
const REFERENCE: char = '\u{200D}';

/// `text` with every `{{var}}` as one [`REFERENCE`].
fn with_marked_references(text: &str) -> String {
    let marked = |segment| match segment {
        Segment::Literal(literal) => literal.replace(REFERENCE, ""),
        Segment::Var { .. } => REFERENCE.to_string(),
        Segment::Escape => String::new(),
    };
    tokens(text).into_iter().map(marked).collect()
}

/// Whether masking treats `text` as one URL.
pub(super) fn is_url(text: &str) -> bool {
    let start = text.trim_start();
    text.contains(":/")
        || text.contains(":\\")
        || start.starts_with("//")
        || start.starts_with("\\\\")
}

/// The part before the last `@` of the host; any number of slashes may lead to it.
static USERINFO: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r#":[\t\r\n]*[/\\][/\\\t\r\n]*([^\s/?#\\"'<>]*)@"#));

/// Whether a URL in `text` has a user or password that is not only references.
pub(super) fn has_userinfo(text: &str) -> bool {
    USERINFO
        .captures_iter(&with_marked_references(text))
        .any(|found| found[1].contains(|c| c != ':' && c != REFERENCE))
}

/// What unquoted text after a sensitive name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Syntax {
    /// A value: `password=x`, `password:x`.
    Data,
    /// A single value such as a variable, where `keycloak:8080` is a host and `token:refresh`
    /// an action: a colon needs a space after it.
    Value,
    /// Code: `token = response.token`.
    Code,
}

struct Assignments {
    quoted: Regex,
    unquoted: Regex,
    unquoted_in_value: Regex,
    element: Regex,
}

static ASSIGNMENTS: LazyLock<Assignments> = LazyLock::new(|| {
    let words = SENSITIVE_WORDS.join("|");
    let unquoted = |separator: &str| {
        constant_regex(&format!(
            r#"(?i)(?:{words})[\w.-]*["']?[ \t]*{separator}[ \t]*([^\s"'`&<>,;{{}}\[\]][^"'`&<>,;{{}}\r\n]*)"#
        ))
    };
    Assignments {
        quoted: constant_regex(&format!(
            r#"(?i)(?:{words})[\w.-]*["'`\]]*\s*[:=,>]\s*(?:"([^"]*)"|'([^']*)'|`([^`]*)`)"#
        )),
        unquoted: unquoted("[:=]"),
        unquoted_in_value: unquoted("(?:=|:[ \t])"),
        element: constant_regex(&format!(
            r"(?i)<[\w:.-]*(?:{words})[\w:.-]*(?:\s[^<>]*)?>\s*([^<\s][^<]*)"
        )),
    }
});

/// A reference and the next name of a `name=value name=value` text.
static NEXT_NAME: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(&format!(r"({REFERENCE})[ \t]+([\w.-]+[ \t]*=)")));

/// Nothing to hide in a reference, a scheme word before one, a name such as an XML
/// namespace, a JavaScript template, or the padding of base64 text.
fn is_harmless(value: &str) -> bool {
    let value = value.replace(REFERENCE, "");
    let value = value.trim();
    value.trim_matches('=').is_empty()
        || ["bearer", "basic", "token"].contains(&value.to_ascii_lowercase().as_str())
        || value.starts_with("http://")
        || value.starts_with("https://")
        || value.contains("${")
}

/// Whether text that is not JSON gives a sensitive name a literal value, or holds a token
/// or URL credentials. Unlike [`is_sensitive`] on the text, the name alone is no reason.
pub(super) fn has_credential(text: &str, syntax: Syntax) -> bool {
    let marked = with_marked_references(text);
    // On its own line, the next name is not taken for the rest of the value.
    let named = without_ordinary_words(&NEXT_NAME.replace_all(&marked, "$1\n$2"));
    let assigns = |regex: &Regex| {
        regex.captures_iter(&named).any(|found| {
            let mut values = found.iter().skip(1).flatten();
            values.any(|value| !is_harmless(value.as_str()))
        })
    };
    is_token_like(text)
        || has_userinfo(text)
        || assigns(&ASSIGNMENTS.quoted)
        || assigns(&ASSIGNMENTS.element)
        || match syntax {
            Syntax::Data => assigns(&ASSIGNMENTS.unquoted),
            Syntax::Value => assigns(&ASSIGNMENTS.unquoted_in_value),
            Syntax::Code => false,
        }
}

#[cfg(test)]
#[path = "mask_detect_tests.rs"]
mod tests;
