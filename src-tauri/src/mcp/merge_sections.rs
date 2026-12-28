//! The smaller sections for [`super::merge`], and what all of its parts share.

use super::mask::{self, is_hidden};
use super::mask_detect::Syntax;
use super::patch::{
    GrpcPatch, MessagePatch, ScriptsPatch, SettingsPatch, SoapPatch, SubscriptionPatch, WsPatch,
    WsdlPatch,
};
use super::{restore, restore_url};
use crate::error::AppError;
use crate::store::types::{
    GrpcSettings, Scripts, Settings, SoapSettings, SubscriptionSettings, WsFormat, WsSettings,
    WsTemplate, WsdlRef,
};

/// `sent`, or the disk value when it was not sent.
pub(super) fn or_disk<T: Clone>(sent: &Option<T>, disk: &T) -> T {
    sent.as_ref().unwrap_or(disk).clone()
}

pub(super) fn newer_papan(field: &str) -> AppError {
    AppError::invalid_input(format!(
        "`{field}` was made by a newer Papan and cannot be replaced or added."
    ))
}

/// Keeps the section on disk when it was not sent.
pub(super) fn section<P, T: Clone>(
    sent: &Option<P>,
    disk: &T,
    merge: impl FnOnce(&P, &T) -> Result<T, AppError>,
) -> Result<T, AppError> {
    match sent {
        Some(sent) => merge(sent, disk),
        None => Ok(disk.clone()),
    }
}

pub(super) fn url(field: &str, sent: &Option<String>, disk: &String) -> Result<String, AppError> {
    section(sent, disk, |sent, disk| restore_url::url(field, sent, disk))
}

pub(super) fn text(
    field: &str,
    sent: &Option<String>,
    disk: &String,
    syntax: Syntax,
    warnings: &mut Vec<String>,
) -> Result<String, AppError> {
    section(sent, disk, |sent, disk| {
        restore::text(field, sent, disk, syntax, warnings)
    })
}

pub(super) fn settings(sent: &SettingsPatch, disk: &Settings) -> Result<Settings, AppError> {
    Ok(Settings {
        follow_redirects: or_disk(&sent.follow_redirects, &disk.follow_redirects),
        timeout_ms: or_disk(&sent.timeout_ms, &disk.timeout_ms),
        verify_tls: or_disk(&sent.verify_tls, &disk.verify_tls),
        http_version: or_disk(&sent.http_version, &disk.http_version),
    })
}

pub(super) fn scripts(
    sent: &ScriptsPatch,
    disk: &Scripts,
    warnings: &mut Vec<String>,
) -> Result<Scripts, AppError> {
    let enabled = or_disk(&sent.enabled, &disk.enabled);
    if enabled && !disk.enabled {
        return Err(AppError::invalid_input(
            "`scripts.enabled` can only be turned on in Papan.",
        ));
    }
    let mut code = |field: &str, sent: &Option<String>, disk: &String| {
        text(field, sent, disk, Syntax::Code, warnings)
    };
    Ok(Scripts {
        enabled,
        pre_request: code("scripts.pre_request", &sent.pre_request, &disk.pre_request)?,
        post_response: code(
            "scripts.post_response",
            &sent.post_response,
            &disk.post_response,
        )?,
    })
}

pub(super) fn wsdl(sent: &WsdlPatch, disk: &WsdlRef) -> Result<WsdlRef, AppError> {
    Ok(WsdlRef {
        url: url("soap.wsdl.url", &sent.url, &disk.url)?,
        file: or_disk(&sent.file, &disk.file),
        service: or_disk(&sent.service, &disk.service),
        port: or_disk(&sent.port, &disk.port),
        operation: or_disk(&sent.operation, &disk.operation),
    })
}

pub(super) fn soap(sent: &SoapPatch, disk: &SoapSettings) -> Result<SoapSettings, AppError> {
    Ok(SoapSettings {
        version: or_disk(&sent.version, &disk.version),
        action: url("soap.action", &sent.action, &disk.action)?,
        wsdl: match &sent.wsdl {
            Some(sent) => Some(wsdl(sent, &disk.wsdl.clone().unwrap_or_default())?),
            None => disk.wsdl.clone(),
        },
    })
}

pub(super) fn ws(
    sent: &WsPatch,
    disk: &WsSettings,
    warnings: &mut Vec<String>,
) -> Result<WsSettings, AppError> {
    Ok(WsSettings {
        subprotocols: section(&sent.subprotocols, &disk.subprotocols, |sent, disk| {
            restore::subprotocols("ws.subprotocols", sent, disk)
        })?,
        messages: section(&sent.messages, &disk.messages, |sent, disk| {
            messages(sent, disk, warnings)
        })?,
    })
}

/// `sent` with what was not sent filled in from the only message of that name.
fn filled(sent: &[MessagePatch], disk: &[WsTemplate]) -> Vec<WsTemplate> {
    let names: Vec<String> = sent.iter().map(|message| message.name.clone()).collect();
    let kept = restore::only_matches(&names, disk, |message| message.name.clone());
    let fill = |(sent, kept): (&MessagePatch, Option<&WsTemplate>)| {
        let format = sent.format.or(kept.map(|kept| kept.format));
        let kept_text = |kept: &WsTemplate| {
            let shown = mask::message(kept);
            // Masking also reformats JSON, which only the same format turns back.
            if is_hidden(&shown) || format == Some(kept.format) {
                shown.text
            } else {
                kept.text.clone()
            }
        };
        WsTemplate {
            name: sent.name.clone(),
            format: format.unwrap_or_default(),
            text: (sent.text.clone())
                .or_else(|| kept.map(kept_text))
                .unwrap_or_default(),
        }
    };
    sent.iter().zip(kept).map(fill).collect()
}

/// `sent` as a change of `disk`, the message of the same name.
fn message(
    sent: &WsTemplate,
    disk: &WsTemplate,
    warnings: &mut Vec<String>,
) -> Result<WsTemplate, AppError> {
    let field = restore::named_field("ws.messages", &sent.name);
    let same_format = sent.format == disk.format;
    if !same_format && is_hidden(&mask::message(disk)) {
        return Err(restore::dropped(&field));
    }
    let known = if same_format { disk.text.as_str() } else { "" };
    let text = match sent.format {
        WsFormat::Binary => restore::opaque(&field, &sent.text, known, warnings),
        WsFormat::Text | WsFormat::Json => {
            restore::text(&field, &sent.text, known, Syntax::Data, warnings)
        }
    };
    Ok(WsTemplate {
        name: sent.name.clone(),
        format: sent.format,
        text: text?,
    })
}

/// Messages are matched by name. Several of one name are only kept all together.
fn messages(
    sent: &[MessagePatch],
    disk: &[WsTemplate],
    warnings: &mut Vec<String>,
) -> Result<Vec<WsTemplate>, AppError> {
    let sent = filled(sent, disk);
    let known = |name: &str| -> Vec<&WsTemplate> {
        disk.iter().filter(|message| message.name == name).collect()
    };
    let unchanged = |sent: &WsTemplate, disk: &WsTemplate| {
        let shown = mask::message(disk).text;
        sent.format == disk.format && restore::keeps(&sent.text, &shown)
    };
    if let Some(lost) = disk.iter().find(|message| {
        is_hidden(&mask::message(message)) && !sent.iter().any(|sent| sent.name == message.name)
    }) {
        return Err(restore::dropped(&restore::named_field(
            "ws.messages",
            &lost.name,
        )));
    }
    let merged = |(index, wanted): (usize, &WsTemplate)| {
        let known = known(&wanted.name);
        let same_name: Vec<&WsTemplate> = sent
            .iter()
            .filter(|other| other.name == wanted.name)
            .collect();
        let position = sent[..index]
            .iter()
            .filter(|other| other.name == wanted.name)
            .count();
        let all_unchanged = known.len() == same_name.len()
            && same_name
                .iter()
                .zip(&known)
                .all(|(sent, disk)| unchanged(sent, disk));
        if all_unchanged {
            return Ok(known[position].clone());
        }
        match known.as_slice() {
            [disk] if same_name.len() == 1 => message(wanted, disk, warnings),
            known if known.iter().any(|disk| is_hidden(&mask::message(disk))) => Err(
                restore::ambiguous(&restore::named_field("ws.messages", &wanted.name)),
            ),
            _ => {
                let empty = WsTemplate {
                    name: wanted.name.clone(),
                    format: wanted.format,
                    text: String::new(),
                };
                message(wanted, &empty, warnings)
            }
        }
    };
    sent.iter().enumerate().map(merged).collect()
}

pub(super) fn subscription(
    sent: &SubscriptionPatch,
    disk: &SubscriptionSettings,
    warnings: &mut Vec<String>,
) -> Result<SubscriptionSettings, AppError> {
    Ok(SubscriptionSettings {
        url: url("subscription.url", &sent.url, &disk.url)?,
        init_payload: text(
            "subscription.init_payload",
            &sent.init_payload,
            &disk.init_payload,
            Syntax::Data,
            warnings,
        )?,
    })
}

pub(super) fn grpc(
    sent: &GrpcPatch,
    disk: &GrpcSettings,
    warnings: &mut Vec<String>,
) -> Result<GrpcSettings, AppError> {
    Ok(GrpcSettings {
        source: or_disk(&sent.source, &disk.source),
        protos: or_disk(&sent.protos, &disk.protos),
        import_paths: or_disk(&sent.import_paths, &disk.import_paths),
        service: or_disk(&sent.service, &disk.service),
        method: or_disk(&sent.method, &disk.method),
        message: text(
            "grpc.message",
            &sent.message,
            &disk.message,
            Syntax::Data,
            warnings,
        )?,
        deadline_ms: or_disk(&sent.deadline_ms, &disk.deadline_ms),
    })
}
