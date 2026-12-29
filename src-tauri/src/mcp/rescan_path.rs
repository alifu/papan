//! Route paths as [`super::rescan`] compares them: without the base URL and the query, and
//! with every way to write a path parameter made the same.

use std::sync::LazyLock;

use regex::Regex;

use crate::store::host_guard::{as_parsed, target};
use crate::vars::template::{is_single_reference, tokens, Segment};

/// Stands for a path parameter.
const PARAMETER: char = '\u{1}';
/// Stands for a parameter that takes the rest of the path.
const REST: char = '\u{2}';

fn constant_regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a constant pattern")
}

/// `*`, `*path`, `:path*`, `{*path}`, `{path...}`, `{path:path}`, `<path:p>`, `[...slug]`.
static CATCH_ALL: LazyLock<Regex> = LazyLock::new(|| {
    constant_regex(concat!(
        r"/(?:\*{1,2}\w*|:\w+(?:\(\.\*\))?[*+]|:\w+\(\.\*\)|\{\*{1,2}\w*\}|\{\w+\.\.\.\}",
        r"|\{\w+:path\}|<path:\w+>|\[{1,2}\.\.\.\w+\]{1,2})(/|$)",
    ))
});

/// `{{id}}`, `{id}`, `{id:\d{4}}`, `${id}`, `<int:id>` (also `<hidden>`), `[id]`.
static BRACKETED: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"\$?\{[^{}]*(?:\{[^{}]*\}[^{}]*)*\}|<[^<>/]*>|\[[^\[\]/]*\]"));

/// `:id`, `:id(\d+)`, `$id`. Not the verb of `/{id}:cancel` or `/users:search`.
static PREFIXED: LazyLock<Regex> =
    LazyLock::new(|| constant_regex(r"([/.~-])[:$][A-Za-z_]\w*(?:\([^()]*\))?"));

#[derive(Debug, Clone)]
pub(super) struct Route {
    /// The text before the path, such as `{{base_url}}`; empty for a scanned route.
    pub origin: String,
    segments: Vec<String>,
}

impl Route {
    /// A path from the scanned code; `None` when it holds a base URL.
    pub fn scanned(path: &str) -> Option<Self> {
        let path = path.trim();
        let based = path.contains("://") || path.starts_with("{{");
        (!based && !path.is_empty()).then(|| Self::new("", path))
    }

    /// The path of a saved URL; `None` when it is empty or all in one variable.
    pub fn saved(url: &str) -> Option<Self> {
        let url = as_parsed(url);
        if url.is_empty() {
            return None;
        }
        if url.starts_with('/') && !url.starts_with("//") {
            return Some(Self::new("", &url));
        }
        let origin = target(&url);
        let end = match tokens(origin).as_slice() {
            // `{{base_url}}users`: the variable ends in a slash.
            [Segment::Var { range, .. }, Segment::Literal(text)]
                if text.starts_with(char::is_alphanumeric) =>
            {
                range.end
            }
            _ => origin.len(),
        };
        let (origin, path) = url.split_at(end);
        let has_path = !path.is_empty() && !path.starts_with(['?', '#']);
        (has_path || !is_single_reference(origin)).then(|| Self::new(origin, path))
    }

    fn new(origin: &str, path: &str) -> Self {
        let path = format!("/{path}");
        let path = CATCH_ALL.replace_all(&path, format!("/{REST}$1"));
        let path = BRACKETED.replace_all(&path, PARAMETER.to_string());
        let path = PREFIXED.replace_all(&path, format!("${{1}}{PARAMETER}"));
        let path = path.split(['?', '#']).next().unwrap_or_default();
        Self {
            origin: origin.to_string(),
            segments: path
                .split('/')
                .filter(|segment| !segment.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }

    pub fn is_same(&self, other: &Self) -> bool {
        self.segments == other.segments
    }

    /// Whether one could be a call of the other: a parameter stands for the other's text.
    pub fn could_be(&self, other: &Self) -> bool {
        covers_rest(&self.segments, &other.segments)
            || covers_rest(&other.segments, &self.segments)
            || all_could_be(&self.segments, &other.segments)
    }

    /// Whether they differ by a leading part only, as when the base URL holds `/api/v1`.
    pub fn differs_by_prefix(&self, other: &Self) -> bool {
        let (short, long) = if self.segments.len() < other.segments.len() {
            (&self.segments, &other.segments)
        } else {
            (&other.segments, &self.segments)
        };
        let tail = &long[long.len() - short.len()..];
        let shares_text = short.iter().zip(tail).any(|(a, b)| a == b && is_text(a));
        short.len() < long.len() && shares_text && all_could_be(short, tail)
    }
}

fn is_text(segment: &str) -> bool {
    !segment.contains([PARAMETER, REST])
}

fn all_could_be(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| covers(a, b) || covers(b, a))
}

/// Whether `pattern` is the same as `text`, or has a parameter where `text` has something.
fn covers(pattern: &str, text: &str) -> bool {
    let marks = [PARAMETER, REST];
    let (Some(first), Some(last)) = (pattern.find(marks), pattern.rfind(marks)) else {
        return pattern == text;
    };
    let (before, after) = (&pattern[..first], &pattern[last + 1..]);
    text.len() > before.len() + after.len() && text.starts_with(before) && text.ends_with(after)
}

/// Whether `pattern` ends in a catch-all that takes what `path` has left.
fn covers_rest(pattern: &[String], path: &[String]) -> bool {
    let Some((last, before)) = pattern.split_last() else {
        return false;
    };
    last.starts_with(REST)
        && path.len() >= before.len()
        && all_could_be(before, &path[..before.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both(url: &str, path: &str) -> (Route, Route) {
        let saved = Route::saved(url).unwrap_or_else(|| panic!("{url}"));
        (
            saved,
            Route::scanned(path).unwrap_or_else(|| panic!("{path}")),
        )
    }

    #[test]
    fn the_base_url_and_the_parameter_syntax_do_not_count() {
        for (url, path) in [
            ("{{base_url}}/users/{{id}}?page=1#top", "/users/:id"),
            ("https://api.test:8080/users/{{id}}/", "/users/{id}"),
            ("{{scheme}}://{{host}}/users/:id", "users/<int:id>"),
            ("{{base_url}}users/{{id}}", r"/users/{id:\d{4}}"),
            ("{{base_url}}/users//{{id}}", "/users/[id]"),
            ("api.test/users/{{id}}", r"/users/:id(\d+)"),
            ("/users/{{id}}", "/users/${id}"),
            ("{{b}}/users/{{id}}", "/users/$id"),
            ("{{b}}/users/{{id}}", "/users/{id:[^/]+}"),
            ("{{b}}/f/{{a}}-{{b}}.json", "/f/:from-:to.json"),
            ("{{b}}/jobs/{{id}}:cancel", "/jobs/{id}:cancel"),
            ("{{b}}/hook/<hidden>", "/hook/{token}"),
            ("{{b}}/", "/"),
            ("https://api.test", "/"),
        ] {
            let (saved, scanned) = both(url, path);
            assert!(
                saved.is_same(&scanned),
                "{url} {path}: {saved:?} {scanned:?}"
            );
        }
    }

    #[test]
    fn other_paths_are_not_the_same_nor_possible() {
        for (url, path) in [
            ("{{b}}/users", "/orders"),
            ("{{b}}/Users", "/users"),
            ("{{b}}/users", "/users/{id}"),
            ("{{b}}/jobs/{{id}}:cancel", "/jobs/{id}:retry"),
            ("{{b}}/users:search", "/users:batch"),
            ("{{b}}/f/{{id}}.json", "/f/index.xml"),
            ("{{b}}/", "/users"),
        ] {
            let (saved, scanned) = both(url, path);
            assert!(!saved.is_same(&scanned), "{url} {path}");
            assert!(!saved.could_be(&scanned), "{url} {path}");
            assert!(!saved.differs_by_prefix(&scanned), "{url} {path}");
        }
    }

    #[test]
    fn a_literal_could_be_a_parameter_or_part_of_a_catch_all() {
        for (url, path) in [
            ("{{b}}/users/123", "/users/{id}"),
            ("{{b}}/{{version}}/users", "/v1/users"),
            ("{{b}}/f/a.json", "/f/{name}.json"),
            ("{{b}}/files/a/b.txt", "/files/*"),
            ("{{b}}/files/a/b.txt", "/files/{path:path}"),
            ("{{b}}/files/a", "/files/[...slug]"),
            ("{{b}}/files/a", "/files/:rest*"),
        ] {
            let (saved, scanned) = both(url, path);
            assert!(!saved.is_same(&scanned), "{url} {path}");
            assert!(saved.could_be(&scanned), "{url} {path}: {scanned:?}");
        }
    }

    #[test]
    fn a_leading_part_may_be_in_the_base_url() {
        for (url, path, expected) in [
            ("{{b}}/users/{{id}}", "/api/v1/users/{id}", true),
            ("{{h}}/api/users/7", "/users/{id}", true),
            ("{{b}}/{{id}}", "/users/{id}", false),
            ("{{b}}/users", "/users/{id}", false),
        ] {
            let (saved, scanned) = both(url, path);
            assert_eq!(saved.differs_by_prefix(&scanned), expected, "{url} {path}");
        }
    }

    #[test]
    fn a_path_that_cannot_be_told_is_none() {
        for url in ["", "  ", "{{users_url}}", "{{users_url}}?a=1"] {
            assert!(Route::saved(url).is_none(), "{url}");
        }
        for path in ["", "https://h/users", "{{base_url}}/users"] {
            assert!(Route::scanned(path).is_none(), "{path}");
        }
    }
}
