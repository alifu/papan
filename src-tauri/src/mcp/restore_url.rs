//! [`super::restore`] for URLs: hidden parameters are kept by name, userinfo by position.

use super::mask::Slot;
use super::mask_detect::HIDDEN;
use super::mask_url::{self, query_piece, split, Parts};
use super::restore::{
    dropped, hides, keeps, match_slots, named_field, new_literal, nothing_to_keep, value, Sent,
};
use crate::error::AppError;

/// How URL encoders write [`HIDDEN`].
const ENCODED_MARKERS: [&str; 2] = ["%3Chidden%3E", "%3chidden%3e"];

fn query(field: &str, sent: &str, disk: &str) -> Result<String, AppError> {
    let name = |piece: &str| {
        let decoded = url::form_urlencoded::parse(piece.as_bytes()).next();
        decoded.map(|(name, _)| name.into_owned())
    };
    let named = |pieces: &str| -> Vec<(String, String)> {
        let pieces = pieces.split('&');
        pieces
            .map(|piece| match piece.split_once('=') {
                Some((_, value)) => (name(piece).unwrap_or_default(), value.to_string()),
                None => (String::new(), piece.to_string()),
            })
            .collect()
    };
    let slots: Vec<Slot> = named(disk)
        .into_iter()
        .zip(disk.split('&').map(query_piece))
        .map(|((key, raw), shown)| Slot {
            shown: match shown.split_once('=') {
                Some((_, value)) => value.to_string(),
                None => shown,
            },
            place: 0,
            key,
            raw,
        })
        .collect();
    let wanted: Vec<Sent> = named(sent)
        .into_iter()
        .map(|(key, value)| Sent {
            key,
            place: 0,
            is_empty: value.is_empty(),
            value,
        })
        .collect();
    let found = match_slots(field, &slots, &wanted)?;
    let finish = |((piece, wanted), raw): ((&str, &Sent), Option<&str>)| match raw {
        Some(raw) => Ok(match piece.split_once('=') {
            Some((name, _)) => format!("{name}={raw}"),
            None => raw.to_string(),
        }),
        None if hides(&query_piece(piece)) => Err(new_literal(&named_field(field, &wanted.key))),
        None => Ok(piece.to_string()),
    };
    let pieces = sent.split('&').zip(&wanted).zip(found).map(finish);
    Ok(pieces.collect::<Result<Vec<_>, _>>()?.join("&"))
}

/// Path and fragment: a hidden value there has no name to find it by.
fn unnamed_parts(field: &str, sent: &Parts, disk: &Parts) -> Result<(), AppError> {
    let shown = |parts: &Parts| {
        let fragment = parts.fragment.map(mask_url::query).unwrap_or_default();
        format!("{}#{fragment}", mask_url::path(parts.path))
    };
    if hides(sent.path) || sent.fragment.is_some_and(hides) {
        Err(nothing_to_keep(field))
    } else if hides(&shown(disk)) {
        Err(dropped(field))
    } else if hides(&shown(sent)) {
        Err(new_literal(field))
    } else {
        Ok(())
    }
}

/// Hidden parameters are kept by name and userinfo by position; a hidden value anywhere
/// else only with the whole URL.
pub(super) fn url(field: &str, sent: &str, disk: &str) -> Result<String, AppError> {
    let sent = ENCODED_MARKERS
        .iter()
        .fold(sent.to_string(), |sent, encoded| {
            sent.replace(encoded, HIDDEN)
        });
    if keeps(&sent, &mask_url::url(disk)) {
        return Ok(disk.to_string());
    }
    let (new, old) = (split(&sent), split(disk));
    unnamed_parts(field, &new, &old)?;
    let old_userinfo = old.userinfo.unwrap_or_default();
    if new.userinfo.is_none() && hides(&mask_url::userinfo(old_userinfo)) {
        return Err(dropped(field));
    }
    let userinfo = value(
        field,
        new.userinfo.unwrap_or_default(),
        old_userinfo,
        mask_url::userinfo,
    )?;
    let query = query(
        field,
        new.query.unwrap_or_default(),
        old.query.unwrap_or_default(),
    )?;
    Ok(new.with(&userinfo, &query))
}
