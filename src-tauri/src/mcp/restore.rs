//! Puts what the read mask hid back into what an assistant sent (plan 14b, "`<hidden>`").
//! Every error names the field, never a value.

use std::collections::HashMap;
use std::hash::Hash;

use super::mask::{self, text_slots, Slot};
use super::mask_detect::{
    has_credential, is_kept, is_sensitive, is_token_like, secret, Syntax, HIDDEN,
};
use super::mask_json::leaves;
use crate::error::AppError;

pub(super) fn nothing_to_keep(field: &str) -> AppError {
    AppError::invalid_input(format!(
        "`{field}` has {HIDDEN} where there is no hidden value to keep. \
         Send {HIDDEN} only where it was read."
    ))
}

pub(super) fn ambiguous(field: &str) -> AppError {
    AppError::invalid_input(format!(
        "`{field}` has more than one hidden value of that name. \
         Send all of them as they were read, or change them in Papan."
    ))
}

pub(super) fn dropped(field: &str) -> AppError {
    AppError::invalid_input(format!(
        "`{field}` holds a hidden value that this change would delete or replace. \
         Keep {HIDDEN} in it, or change it in Papan."
    ))
}

pub(super) fn new_literal(field: &str) -> AppError {
    AppError::invalid_input(format!(
        "`{field}` looks like a literal secret. \
         Use a variable such as {{{{name}}}} and let the user set its value in Papan."
    ))
}

/// `list` alone, or with the name of its row.
pub(super) fn named_field(list: &str, name: &str) -> String {
    if name.is_empty() {
        list.to_string()
    } else {
        format!("{list}: {name}")
    }
}

pub(super) fn hides(shown: &str) -> bool {
    shown.contains(HIDDEN)
}

/// Whether `sent` means "keep the disk value".
pub(super) fn keeps(sent: &str, shown: &str) -> bool {
    sent == shown || (sent.is_empty() && hides(shown))
}

/// One value: the disk's when `sent` is what `show` makes of it, otherwise `sent`. A
/// hidden disk value is never replaced, not even by a variable.
pub(super) fn value(
    field: &str,
    sent: &str,
    disk: &str,
    show: impl Fn(&str) -> String,
) -> Result<String, AppError> {
    if keeps(sent, &show(disk)) {
        Ok(disk.to_string())
    } else if hides(sent) {
        Err(nothing_to_keep(field))
    } else if hides(&show(disk)) {
        Err(dropped(field))
    } else if hides(&show(sent)) {
        Err(new_literal(field))
    } else {
        Ok(sent.to_string())
    }
}

/// A sent value to be matched with the [`Slot`]s of the same name.
pub(super) struct Sent {
    pub key: String,
    pub place: u64,
    pub value: String,
    pub is_empty: bool,
}

impl Sent {
    fn keeps(&self, slot: &Slot) -> bool {
        self.value == slot.shown || (self.is_empty && hides(&slot.shown))
    }
}

fn by_key<'a, T>(items: &'a [T], key: impl Fn(&T) -> &str) -> HashMap<&'a str, Vec<&'a T>>
where
    T: 'a,
{
    let mut groups: HashMap<&str, Vec<&T>> = HashMap::new();
    for item in items {
        // Borrowed from `item`, which lives as long as `items`.
        groups.entry(key(item)).or_default().push(item);
    }
    groups
}

/// The raw text shown as `K`; `None` when it stands for several.
type Raws<'a, K> = HashMap<K, Option<&'a str>>;

fn raws<'a, K: Hash + Eq>(slots: impl Iterator<Item = (K, &'a str)>) -> Raws<'a, K> {
    let mut found = Raws::new();
    for (key, raw) in slots {
        let known = found.entry(key).or_insert(Some(raw));
        if *known != Some(raw) {
            *known = None;
        }
    }
    found
}

/// The values of one name. `None` stands for a value that is new.
fn match_group<'a>(
    field: &str,
    slots: &[&'a Slot],
    sent: &[&Sent],
) -> Result<Vec<Option<&'a str>>, AppError> {
    let unchanged = slots.len() == sent.len()
        && slots
            .iter()
            .zip(sent)
            .all(|(slot, sent)| slot.place == sent.place && sent.keeps(slot));
    if unchanged {
        return Ok(slots.iter().map(|slot| Some(slot.raw.as_str())).collect());
    }
    let shown = raws(slots.iter().map(|s| (s.shown.as_str(), s.raw.as_str())));
    let hidden = slots.iter().filter(|slot| hides(&slot.shown));
    let hidden = raws(hidden.map(|slot| ((), slot.raw.as_str())));
    let find = |sent: &&Sent| {
        let known = shown.get(sent.value.as_str());
        let known = known.or_else(|| hidden.get(&()).filter(|_| sent.is_empty));
        let marked = hides(&sent.value) || sent.is_empty;
        match known {
            Some(Some(raw)) => Ok(Some(*raw)),
            Some(None) if marked => Err(ambiguous(field)),
            None if hides(&sent.value) => Err(nothing_to_keep(field)),
            Some(None) | None => Ok(None),
        }
    };
    let found = sent.iter().map(find).collect::<Result<Vec<_>, _>>()?;
    // Counted, so that one of two equal hidden values cannot be replaced either.
    let mut unused: HashMap<&str, usize> = HashMap::new();
    for slot in slots.iter().filter(|slot| hides(&slot.shown)) {
        *unused.entry(slot.raw.as_str()).or_default() += 1;
    }
    for raw in found.iter().flatten() {
        if let Some(count) = unused.get_mut(raw) {
            *count = count.saturating_sub(1);
        }
    }
    if unused.values().any(|count| *count > 0) {
        return Err(dropped(field));
    }
    Ok(found)
}

/// The raw text to put in each sent place, or `None` where the sent value is new.
pub(super) fn match_slots<'a>(
    field: &str,
    slots: &'a [Slot],
    sent: &[Sent],
) -> Result<Vec<Option<&'a str>>, AppError> {
    let disk = by_key(slots, |slot| &slot.key);
    let wanted = by_key(sent, |sent| &sent.key);
    for (key, slots) in &disk {
        if !wanted.contains_key(key) && slots.iter().any(|slot| hides(&slot.shown)) {
            return Err(dropped(&named_field(field, key)));
        }
    }
    let mut groups = HashMap::new();
    for (key, sent) in wanted {
        let slots = disk.get(key).map_or(&[][..], Vec::as_slice);
        let found = match_group(&named_field(field, key), slots, &sent)?;
        groups.insert(key, found.into_iter());
    }
    // Groups keep the order of `sent`, so each value is the next one of its group.
    let next = |sent: &Sent| groups.get_mut(sent.key.as_str())?.next()?;
    Ok(sent.iter().map(next).collect())
}

/// For each sent name, the entry of `disk` that is the only one of that name, if it was
/// also sent once. What was not sent of it is kept.
pub(super) fn only_matches<'a, T>(
    sent: &[String],
    disk: &'a [T],
    key: impl Fn(&T) -> String,
) -> Vec<Option<&'a T>> {
    let mut on_disk: HashMap<String, Vec<&T>> = HashMap::new();
    for entry in disk {
        on_disk.entry(key(entry)).or_default().push(entry);
    }
    let mut times: HashMap<&str, usize> = HashMap::new();
    for name in sent {
        *times.entry(name).or_default() += 1;
    }
    let only = |name: &String| match on_disk.get(name).map(Vec::as_slice) {
        Some([entry]) if times.get(name.as_str()) == Some(&1) => Some(*entry),
        _ => None,
    };
    sent.iter().map(only).collect()
}

/// A row of a list: its name and value.
pub(super) type Row<'a> = (&'a str, &'a str);

/// The value of each sent row.
pub(super) fn rows(
    field: &str,
    sent: &[Row],
    disk: &[Row],
    key: impl Fn(&str) -> String,
) -> Result<Vec<String>, AppError> {
    let slots: Vec<Slot> = disk
        .iter()
        .map(|(name, value)| Slot {
            key: key(name),
            place: 0,
            shown: mask::named(name, value),
            raw: (*value).to_string(),
        })
        .collect();
    let wanted: Vec<Sent> = sent
        .iter()
        .map(|(name, value)| Sent {
            key: key(name),
            place: 0,
            value: (*value).to_string(),
            is_empty: value.is_empty(),
        })
        .collect();
    let found = match_slots(field, &slots, &wanted)?;
    let finish = |((name, value), raw): (&Row, Option<&str>)| match raw {
        Some(raw) => Ok(raw.to_string()),
        None if hides(&mask::named(name, value)) => Err(new_literal(&named_field(field, name))),
        None => Ok((*value).to_string()),
    };
    sent.iter().zip(found).map(finish).collect()
}

fn json_text(field: &str, sent: &str, disk: &str) -> Result<Option<String>, AppError> {
    let Some(leaves) = leaves(sent) else {
        return Ok(None);
    };
    let wanted: Vec<Sent> = leaves
        .iter()
        .map(|leaf| Sent {
            key: leaf.key.clone(),
            place: leaf.place,
            value: leaf.value.to_string(),
            is_empty: leaf.value == "",
        })
        .collect();
    let slots = text_slots(disk);
    let found = match_slots(field, &slots, &wanted)?;
    let mut restored = String::with_capacity(sent.len());
    let mut copied = 0;
    for (leaf, raw) in leaves.iter().zip(found) {
        let Some(raw) = raw else {
            if hides(&leaf.shown()) {
                return Err(new_literal(&named_field(field, &leaf.key)));
            }
            continue;
        };
        restored.push_str(&sent[copied..leaf.range.start]);
        restored.push_str(raw);
        copied = leaf.range.end;
    }
    restored.push_str(&sent[copied..]);
    Ok(Some(restored))
}

/// A body, script or message. Hidden JSON members are kept by name; other text only whole.
pub(super) fn text(
    field: &str,
    sent: &str,
    disk: &str,
    syntax: Syntax,
    warnings: &mut Vec<String>,
) -> Result<String, AppError> {
    let shown = mask::text(disk);
    if keeps(sent, &shown) {
        return Ok(disk.to_string());
    }
    if hides(&shown) && leaves(disk).is_none() {
        return Err(if hides(sent) {
            nothing_to_keep(field)
        } else {
            dropped(field)
        });
    }
    if let Some(restored) = json_text(field, sent, disk)? {
        return Ok(restored);
    }
    if hides(sent) {
        return Err(nothing_to_keep(field));
    }
    if hides(&shown) {
        return Err(dropped(field));
    }
    if has_credential(sent, syntax) {
        return Err(new_literal(field));
    }
    if !is_kept(sent) {
        warnings.push(unchecked(field));
    }
    Ok(sent.to_string())
}

fn unchecked(field: &str) -> String {
    format!("`{field}` could not be checked for secrets. Make sure it uses variables for them.")
}

/// A value that cannot be read at all, such as an encoded binary message.
pub(super) fn opaque(
    field: &str,
    sent: &str,
    disk: &str,
    warnings: &mut Vec<String>,
) -> Result<String, AppError> {
    let shown = secret(disk);
    if keeps(sent, &shown) {
        return Ok(disk.to_string());
    }
    if hides(sent) {
        return Err(nothing_to_keep(field));
    }
    if hides(&shown) {
        return Err(dropped(field));
    }
    if !is_kept(sent) {
        warnings.push(unchecked(field));
    }
    Ok(sent.to_string())
}

/// A list without names, so a hidden entry is kept only with the whole list.
pub(super) fn subprotocols(
    field: &str,
    sent: &[String],
    disk: &[String],
) -> Result<Vec<String>, AppError> {
    let shown = mask::subprotocols(disk);
    if sent == shown {
        return Ok(disk.to_vec());
    }
    if sent.iter().any(|entry| hides(entry)) {
        return Err(nothing_to_keep(field));
    }
    if shown.iter().any(|entry| hides(entry)) {
        return Err(dropped(field));
    }
    // `access_token, {{token}}` names the secret in one entry and holds it in another.
    let names_secret = sent.iter().any(|entry| is_sensitive(entry));
    let literal = |entry: &String| !is_sensitive(entry) && !is_kept(entry);
    if sent.iter().any(|entry| is_token_like(entry)) || (names_secret && sent.iter().any(literal)) {
        return Err(new_literal(field));
    }
    Ok(sent.to_vec())
}
