//! The root fields that a GraphQL request asks for. Reads only as much of the language as
//! that takes; the document may hold `{{var}}`.

use std::sync::LazyLock;

use regex::Regex;
use rmcp::schemars;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationType {
    Query,
    Mutation,
    Subscription,
}

impl OperationType {
    pub fn word(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Mutation => "mutation",
            Self::Subscription => "subscription",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Self::Query, Self::Mutation, Self::Subscription]
            .into_iter()
            .find(|kind| kind.word() == word)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Operation {
    pub kind: OperationType,
    /// Empty for an anonymous operation.
    pub name: String,
    /// Without aliases and introspection fields such as `__typename`.
    pub fields: Vec<String>,
    /// More fields come from a fragment, which is not followed.
    pub has_fragment: bool,
}

/// Block string, string, comment, `{{var}}`, `...`, name, or one other character.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(?s)"""(?:\\"""|.)*?"""|"(?:\\.|[^"\\\n])*"|#[^\n]*"#,
        r"|\{\{[^{}\n]*\}\}|\.\.\.|[A-Za-z_][A-Za-z0-9_]*|\S",
    ))
    .expect("a constant pattern")
});

fn is_name(token: &str) -> bool {
    token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}

/// Whether the name at `at` is not an alias, part of a fragment, or a built-in field.
fn is_root_field(tokens: &[&str], at: usize) -> bool {
    let before = |back: usize| at.checked_sub(back).map_or("", |i| tokens[i]);
    let is_alias = tokens.get(at + 1) == Some(&":");
    let is_spread = before(1) == "..." || (before(1) == "on" && before(2) == "...");
    !is_alias && !is_spread && !tokens[at].starts_with("__")
}

/// The tokens that matter: no strings and no comments.
fn tokens(document: &str) -> Vec<&str> {
    TOKEN
        .find_iter(document)
        .map(|found| found.as_str())
        .filter(|token| !token.starts_with(['"', '#']))
        .collect()
}

fn operations(document: &str) -> Vec<Operation> {
    let tokens = tokens(document);
    let previous = |at: usize| at.checked_sub(1).map_or("", |i| tokens[i]);
    let new = |kind| Operation {
        kind,
        name: String::new(),
        fields: Vec::new(),
        has_fragment: false,
    };
    let mut found = Vec::new();
    let mut current: Option<Operation> = None;
    let mut in_fragment = false;
    let (mut braces, mut parens) = (0_usize, 0_usize);
    for (at, &token) in tokens.iter().enumerate() {
        match token {
            "(" => parens += 1,
            ")" => parens = parens.saturating_sub(1),
            _ if parens > 0 => {}
            "{" => {
                braces += 1;
                if current.is_none() && !in_fragment {
                    current = Some(new(OperationType::Query));
                }
            }
            "}" => {
                braces = braces.saturating_sub(1);
                if braces == 0 {
                    found.extend(current.take());
                    in_fragment = false;
                }
            }
            "..." if braces == 1 => {
                if let Some(operation) = &mut current {
                    operation.has_fragment = true;
                }
            }
            _ if !is_name(token) || previous(at) == "@" => {}
            _ if braces == 0 => match &mut current {
                Some(operation) if OperationType::parse(previous(at)).is_some() => {
                    operation.name = token.to_string();
                }
                Some(_) => {}
                None if token == "fragment" => in_fragment = true,
                None if !in_fragment => current = OperationType::parse(token).map(new),
                None => {}
            },
            _ if braces == 1 && is_root_field(&tokens, at) => {
                if let Some(operation) = &mut current {
                    operation.fields.push(token.to_string());
                }
            }
            _ => {}
        }
    }
    found
}

/// The operation that Send runs: the named one, or the only one. `None` when that is unclear.
pub(super) fn selected(document: &str, name: &str) -> Option<Operation> {
    let mut all = operations(document);
    if let Some(at) = all.iter().position(|operation| operation.name == name) {
        return Some(all.swap_remove(at));
    }
    if all.len() == 1 {
        all.pop()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(document: &str, name: &str) -> Option<(&'static str, String, bool)> {
        let found = selected(document, name)?;
        Some((
            found.kind.word(),
            found.fields.join(","),
            found.has_fragment,
        ))
    }

    #[test]
    fn finds_the_root_fields_of_the_operation_that_is_sent() {
        let two = "query A { a } mutation B { b }";
        for (document, name, expected) in [
            ("{ user { name } orders }", "", Some(("query", "user,orders", false))),
            (
                "query Q($a: In = {x: 1}, $b: ID!) @live { me: user(id: $b, f: {y: {{y}}}) @include(if: $b) { id } }",
                "",
                Some(("query", "user", false)),
            ),
            (
                "# { no }\nmutation { say(text: \"} { x\", more: \"\"\"} \\\"\"\" {\"\"\") __typename }",
                "",
                Some(("mutation", "say", false)),
            ),
            ("subscription S { ticks }", "Old", Some(("subscription", "ticks", false))),
            ("fragment F on Query { b } query Q { a ...F c }", "Q", Some(("query", "a,c", true))),
            ("{ ... on Query { b } on }", "", Some(("query", "on", true))),
            ("query query { query }", "query", Some(("query", "query", false))),
            (two, "B", Some(("mutation", "b", false))),
            (two, "", None),
            ("", "", None),
            ("not graphql", "", None),
        ] {
            let expected = expected.map(|(kind, fields, more)| (kind, fields.to_string(), more));
            assert_eq!(read(document, name), expected, "{document}");
        }
    }
}
