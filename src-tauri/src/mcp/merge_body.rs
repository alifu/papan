//! The lists of names and values, and the body, for [`super::merge`].

use super::mask::{self, is_hidden};
use super::mask_detect::Syntax;
use super::merge_sections::{newer_papan, section, text};
use super::patch::{BodyPatch, PairPatch, PartPatch, RowPatch};
use super::restore::{self, dropped, Row};
use crate::error::AppError;
use crate::store::types::{Body, KeyValue, Pair, Part};

/// The sent value, or what is shown of the disk's, which [`restore::rows`] then keeps.
fn sent_value(sent: &Option<String>, disk: Option<Row>) -> String {
    let shown = || disk.map(|(name, value)| mask::named(name, value));
    sent.clone().or_else(shown).unwrap_or_default()
}

pub(super) fn pairs(field: &str, sent: &[PairPatch], disk: &[Pair]) -> Result<Vec<Pair>, AppError> {
    let names: Vec<String> = sent.iter().map(|row| row.name.clone()).collect();
    let kept = restore::only_matches(&names, disk, |row| row.name.clone());
    let filled: Vec<Pair> = sent
        .iter()
        .zip(kept)
        .map(|(row, disk)| Pair {
            name: row.name.clone(),
            value: sent_value(&row.value, disk.map(|disk| (&*disk.name, &*disk.value))),
        })
        .collect();
    let wanted: Vec<Row> = filled.iter().map(|r| (&*r.name, &*r.value)).collect();
    let known: Vec<Row> = disk.iter().map(|r| (&*r.name, &*r.value)).collect();
    let values = restore::rows(field, &wanted, &known, str::to_string)?;
    let row = |(row, value): (&Pair, String)| Pair {
        value,
        ..row.clone()
    };
    Ok(filled.iter().zip(values).map(row).collect())
}

pub(super) fn key_values(
    field: &str,
    sent: &[RowPatch],
    disk: &[KeyValue],
    key: impl Fn(&str) -> String,
) -> Result<Vec<KeyValue>, AppError> {
    let names: Vec<String> = sent.iter().map(|row| key(&row.name)).collect();
    let kept = restore::only_matches(&names, disk, |row| key(&row.name));
    let filled: Vec<KeyValue> = sent
        .iter()
        .zip(kept)
        .map(|(row, disk)| KeyValue {
            name: row.name.clone(),
            value: sent_value(&row.value, disk.map(|disk| (&*disk.name, &*disk.value))),
            enabled: row.enabled.unwrap_or(disk.is_none_or(|disk| disk.enabled)),
        })
        .collect();
    let wanted: Vec<Row> = filled.iter().map(|r| (&*r.name, &*r.value)).collect();
    let known: Vec<Row> = disk.iter().map(|r| (&*r.name, &*r.value)).collect();
    let values = restore::rows(field, &wanted, &known, key)?;
    let row = |(row, value): (&KeyValue, String)| KeyValue {
        value,
        ..row.clone()
    };
    Ok(filled.iter().zip(values).map(row).collect())
}

/// A path could name any file of the user, and Send would upload it.
fn new_file(field: &str) -> AppError {
    AppError::invalid_input(format!(
        "`{field}` cannot get a new or changed file path here. Ask the user to pick the file \
         in Papan."
    ))
}

/// The file of a sent part: a path is only accepted from a part of the same name.
fn part_file(
    field: &str,
    sent: &PartPatch,
    kept: Option<&Part>,
    disk: &[Part],
) -> Result<Option<String>, AppError> {
    if sent.file.is_none() {
        return Ok(kept.and_then(|part| part.file.clone()));
    }
    if disk
        .iter()
        .any(|part| part.name == sent.name && part.file == sent.file)
    {
        return Ok(sent.file.clone());
    }
    Err(new_file(&restore::named_field(field, &sent.name)))
}

fn parts(field: &str, sent: &[PartPatch], disk: &[Part]) -> Result<Vec<Part>, AppError> {
    let names: Vec<String> = sent.iter().map(|part| part.name.clone()).collect();
    let kept = restore::only_matches(&names, disk, |part| part.name.clone());
    let filled = sent
        .iter()
        .zip(kept)
        .map(|(part, kept)| {
            Ok(Part {
                name: part.name.clone(),
                value: sent_value(&part.value, kept.map(|kept| (&*kept.name, &*kept.value))),
                file: part_file(field, part, kept, disk)?,
                enabled: part.enabled.unwrap_or(kept.is_none_or(|kept| kept.enabled)),
            })
        })
        .collect::<Result<Vec<Part>, AppError>>()?;
    let wanted: Vec<Row> = filled.iter().map(|r| (&*r.name, &*r.value)).collect();
    let known: Vec<Row> = disk.iter().map(|r| (&*r.name, &*r.value)).collect();
    let values = restore::rows(field, &wanted, &known, str::to_string)?;
    let part = |(part, value): (&Part, String)| Part {
        value,
        ..part.clone()
    };
    Ok(filled.iter().zip(values).map(part).collect())
}

/// An empty body of the sent type, to merge into when the type changes.
fn empty_body(sent: &BodyPatch) -> Body {
    let text = String::new;
    match sent {
        BodyPatch::None {} => Body::None,
        BodyPatch::Json { .. } => Body::Json { text: text() },
        BodyPatch::Xml { .. } => Body::Xml { text: text() },
        BodyPatch::Text { .. } => Body::Text { text: text() },
        BodyPatch::Form { .. } => Body::Form { fields: Vec::new() },
        BodyPatch::Multipart { .. } => Body::Multipart { parts: Vec::new() },
        BodyPatch::Binary { .. } => Body::Binary { file: None },
        BodyPatch::Graphql { .. } => Body::Graphql {
            query: text(),
            variables: text(),
            operation_name: text(),
        },
        BodyPatch::Unsupported {} => Body::Unsupported,
    }
}

pub(super) fn body(
    sent: &BodyPatch,
    disk: &Body,
    warnings: &mut Vec<String>,
) -> Result<Body, AppError> {
    let empty = empty_body(sent);
    let same_type = std::mem::discriminant(&empty) == std::mem::discriminant(disk);
    if !same_type {
        if *disk == Body::Unsupported || empty == Body::Unsupported {
            return Err(newer_papan("body"));
        }
        if is_hidden(&mask::body(disk)) {
            return Err(dropped("body"));
        }
    }
    let mut data = |sent: &Option<String>, disk: &String| {
        text("body.text", sent, disk, Syntax::Data, warnings)
    };
    Ok(match (sent, if same_type { disk } else { &empty }) {
        (BodyPatch::Json { text }, Body::Json { text: disk }) => Body::Json {
            text: data(text, disk)?,
        },
        (BodyPatch::Xml { text }, Body::Xml { text: disk }) => Body::Xml {
            text: data(text, disk)?,
        },
        (BodyPatch::Text { text }, Body::Text { text: disk }) => Body::Text {
            text: data(text, disk)?,
        },
        (BodyPatch::Form { fields }, Body::Form { fields: disk }) => Body::Form {
            fields: section(fields, disk, |sent, disk| {
                key_values("body.fields", sent, disk, str::to_string)
            })?,
        },
        (BodyPatch::Multipart { parts: sent }, Body::Multipart { parts: disk }) => {
            Body::Multipart {
                parts: section(sent, disk, |sent, disk| parts("body.parts", sent, disk))?,
            }
        }
        (BodyPatch::Binary { file }, Body::Binary { file: disk }) => {
            if file.is_some() && file != disk {
                return Err(new_file("body.file"));
            }
            Body::Binary { file: disk.clone() }
        }
        (
            BodyPatch::Graphql {
                query,
                variables,
                operation_name,
            },
            Body::Graphql {
                query: disk_query,
                variables: disk_variables,
                operation_name: disk_name,
            },
        ) => Body::Graphql {
            query: text("body.query", query, disk_query, Syntax::Code, warnings)?,
            variables: text(
                "body.variables",
                variables,
                disk_variables,
                Syntax::Data,
                warnings,
            )?,
            operation_name: section(operation_name, disk_name, |sent, disk| {
                restore::value("body.operation_name", sent, disk, mask::plain)
            })?,
        },
        (_, unchanged) => unchanged.clone(),
    })
}
