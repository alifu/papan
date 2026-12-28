//! The members of a JSON text one by one, with the place each takes in the text, so a
//! hidden one can be put back without rewriting the rest of what was sent.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use serde_json::Value;

use super::mask::{masked_json, masked_member};
use super::mask_detect::{is_sensitive, HIDDEN};

/// A value that is masked as a whole: a scalar, an empty container, or anything under a
/// sensitive name.
#[derive(Debug)]
pub(super) struct Leaf {
    /// The nearest member name around it; empty at the top level.
    pub key: String,
    /// Where it is. An array item counts as elsewhere once anything visible in it changes,
    /// so the secrets of two items cannot trade places unnoticed.
    pub place: u64,
    pub range: Range<usize>,
    pub value: Value,
}

fn step(place: u64, by: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    (place, by).hash(&mut hasher);
    hasher.finish()
}

/// Walks text that is known to be valid JSON.
struct Walker<'a> {
    text: &'a str,
    at: usize,
    leaves: Vec<Leaf>,
}

impl Walker<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// Moves to the next byte that is not a space, comma or colon.
    fn skip_gap(&mut self) {
        while self
            .peek()
            .is_some_and(|byte| byte.is_ascii_whitespace() || b",:".contains(&byte))
        {
            self.at += 1;
        }
    }

    fn skip_string(&mut self) {
        self.at += 1;
        while let Some(byte) = self.peek() {
            self.at += if byte == b'\\' { 2 } else { 1 };
            if byte == b'"' {
                return;
            }
        }
    }

    fn skip_value(&mut self) {
        let mut depth = 0_usize;
        while let Some(byte) = self.peek() {
            match byte {
                b'"' => self.skip_string(),
                b'{' | b'[' => {
                    depth += 1;
                    self.at += 1;
                }
                b'}' | b']' => {
                    depth -= 1;
                    self.at += 1;
                }
                _ => {
                    while self
                        .peek()
                        .is_some_and(|b| !b.is_ascii_whitespace() && !b",:]}\"[{".contains(&b))
                    {
                        self.at += 1;
                    }
                }
            }
            if depth == 0 {
                return;
            }
            self.skip_gap();
        }
    }

    fn parsed(&self, range: &Range<usize>) -> Option<Value> {
        serde_json::from_str(&self.text[range.clone()]).ok()
    }

    fn push(&mut self, key: &str, place: u64, range: Range<usize>) -> Option<()> {
        let value = self.parsed(&range)?;
        self.leaves.push(Leaf {
            key: key.to_string(),
            place,
            range,
            value,
        });
        Some(())
    }

    fn value(&mut self, key: &str, place: u64) -> Option<()> {
        self.skip_gap();
        let start = self.at;
        self.skip_value();
        let end = self.at;
        let inner = self.text[start..end].get(1..end - start - 1);
        let is_empty = inner.is_none_or(|inner| inner.trim().is_empty());
        let open = self.text.as_bytes()[start];
        if is_sensitive(key) || is_empty || !b"{[".contains(&open) {
            return self.push(key, place, start..end);
        }
        self.at = start + 1;
        if open == b'{' {
            self.members(place)?;
        } else {
            self.items(key, place)?;
        }
        self.at = end;
        Some(())
    }

    fn members(&mut self, place: u64) -> Option<()> {
        self.skip_gap();
        while self.peek()? != b'}' {
            let start = self.at;
            self.skip_string();
            let range = start..self.at;
            let Value::String(name) = self.parsed(&range)? else {
                return None;
            };
            if name.contains(HIDDEN) {
                // Reported as a value: a marker in a name keeps nothing either.
                self.push(&name, place, range)?;
            }
            self.value(&name, step(place, &name))?;
            self.skip_gap();
        }
        Some(())
    }

    fn items(&mut self, key: &str, place: u64) -> Option<()> {
        self.skip_gap();
        let mut index = 0_usize;
        while self.peek()? != b']' {
            let start = self.at;
            self.skip_value();
            let shown = masked_json(self.parsed(&(start..self.at))?).to_string();
            self.at = start;
            self.value(key, step(place, (index, shown)))?;
            self.skip_gap();
            index += 1;
        }
        Some(())
    }
}

/// The leaves of `text` in order, or `None` when it is not JSON.
pub(super) fn leaves(text: &str) -> Option<Vec<Leaf>> {
    serde_json::from_str::<Value>(text).ok()?;
    let mut walker = Walker {
        text,
        at: 0,
        leaves: Vec::new(),
    };
    walker.value("", 0)?;
    Some(walker.leaves)
}

impl Leaf {
    /// The JSON text the assistant is shown for it.
    pub fn shown(&self) -> String {
        masked_member(&self.key, self.value.clone()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_are_found_with_their_exact_text() {
        let text =
            r#" {"a" : [1, {"b":"x\"}","token":{"c":[1, 2]}}, [] ], "d\u0065":-1.50e1 ,"f":null} "#;

        let found: Vec<_> = leaves(text)
            .unwrap()
            .into_iter()
            .map(|leaf| (leaf.key, text[leaf.range].to_string()))
            .collect();

        let expected = [
            ("a", "1"),
            ("b", r#""x\"}""#),
            ("token", r#"{"c":[1, 2]}"#),
            ("a", "[]"),
            ("de", "-1.50e1"),
            ("f", "null"),
        ];
        assert_eq!(
            found,
            expected.map(|(key, text)| (key.to_string(), text.to_string()))
        );
        assert!(leaves("{").is_none());
        assert_eq!(leaves("7").unwrap().len(), 1);
    }
}
