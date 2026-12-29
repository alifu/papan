//! The auth section for [`super::merge`].

use std::mem::discriminant;

use super::mask::{self, is_hidden};
use super::mask_detect::secret;
use super::merge_sections::{newer_papan, or_disk, section, url};
use super::patch::AuthPatch;
use super::restore::{self, dropped};
use crate::error::AppError;
use crate::store::types::{ApiKeyPlacement, Auth, ClientAuth, OAuthGrant};

/// Empty auth of the sent type, to merge into when the type changes.
fn empty_auth(sent: &AuthPatch) -> Auth {
    let text = String::new;
    match sent {
        AuthPatch::None {} => Auth::None,
        AuthPatch::Basic { .. } => Auth::Basic {
            username: text(),
            password: text(),
        },
        AuthPatch::Bearer { .. } => Auth::Bearer { token: text() },
        AuthPatch::ApiKey { .. } => Auth::ApiKey {
            name: text(),
            value: text(),
            placement: ApiKeyPlacement::default(),
        },
        AuthPatch::Digest { .. } => Auth::Digest {
            username: text(),
            password: text(),
        },
        AuthPatch::Oauth2 { .. } => Auth::Oauth2 {
            grant: OAuthGrant::default(),
            auth_url: text(),
            token_url: text(),
            client_id: text(),
            client_secret: text(),
            scope: text(),
            client_auth: ClientAuth::default(),
            redirect_port: 0,
        },
        AuthPatch::Unsupported {} => Auth::Unsupported,
    }
}

fn secret_value(field: &str, sent: &Option<String>, disk: &String) -> Result<String, AppError> {
    section(sent, disk, |sent, disk| {
        restore::value(field, sent, disk, secret)
    })
}

fn plain_value(field: &str, sent: &Option<String>, disk: &String) -> Result<String, AppError> {
    section(sent, disk, |sent, disk| {
        restore::value(field, sent, disk, mask::plain)
    })
}

pub(super) fn auth(sent: &AuthPatch, disk: &Auth) -> Result<Auth, AppError> {
    let empty = empty_auth(sent);
    let same_type = discriminant(&empty) == discriminant(disk);
    if !same_type {
        if *disk == Auth::Unsupported || empty == Auth::Unsupported {
            return Err(newer_papan("auth"));
        }
        if is_hidden(&mask::auth(disk)) {
            return Err(dropped("auth"));
        }
    }
    Ok(match (sent, if same_type { disk } else { &empty }) {
        (
            AuthPatch::Basic { username, password },
            Auth::Basic {
                username: disk_username,
                password: disk_password,
            },
        ) => Auth::Basic {
            username: plain_value("auth.username", username, disk_username)?,
            password: secret_value("auth.password", password, disk_password)?,
        },
        (
            AuthPatch::Digest { username, password },
            Auth::Digest {
                username: disk_username,
                password: disk_password,
            },
        ) => Auth::Digest {
            username: plain_value("auth.username", username, disk_username)?,
            password: secret_value("auth.password", password, disk_password)?,
        },
        (AuthPatch::Bearer { token }, Auth::Bearer { token: disk }) => Auth::Bearer {
            token: secret_value("auth.token", token, disk)?,
        },
        (
            AuthPatch::ApiKey {
                name,
                value,
                placement,
            },
            Auth::ApiKey {
                name: disk_name,
                value: disk_value,
                placement: disk_placement,
            },
        ) => Auth::ApiKey {
            name: or_disk(name, disk_name),
            value: secret_value("auth.value", value, disk_value)?,
            placement: or_disk(placement, disk_placement),
        },
        (sent @ AuthPatch::Oauth2 { .. }, disk) => oauth2(sent, disk)?,
        (_, unchanged) => unchanged.clone(),
    })
}

fn oauth2(sent: &AuthPatch, disk: &Auth) -> Result<Auth, AppError> {
    let (
        AuthPatch::Oauth2 {
            grant,
            auth_url,
            token_url,
            client_id,
            client_secret,
            scope,
            client_auth,
            redirect_port,
        },
        Auth::Oauth2 {
            grant: disk_grant,
            auth_url: disk_auth_url,
            token_url: disk_token_url,
            client_id: disk_client_id,
            client_secret: disk_client_secret,
            scope: disk_scope,
            client_auth: disk_client_auth,
            redirect_port: disk_redirect_port,
        },
    ) = (sent, disk)
    else {
        return Ok(disk.clone());
    };
    Ok(Auth::Oauth2 {
        grant: or_disk(grant, disk_grant),
        auth_url: url("auth.auth_url", auth_url, disk_auth_url)?,
        token_url: url("auth.token_url", token_url, disk_token_url)?,
        client_id: plain_value("auth.client_id", client_id, disk_client_id)?,
        client_secret: secret_value("auth.client_secret", client_secret, disk_client_secret)?,
        scope: or_disk(scope, disk_scope),
        client_auth: or_disk(client_auth, disk_client_auth),
        redirect_port: or_disk(redirect_port, disk_redirect_port),
    })
}
