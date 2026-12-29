//! What a write tool may send of a request (plan 14b, "Tools"). Every key is optional: an
//! unsent (or null) key keeps the value on disk, a sent list replaces the list. In a row,
//! part or message it keeps the value of the only one of that name, or is the default.

use rmcp::schemars;
use serde::Deserialize;

use crate::store::types::{
    ApiKeyPlacement, ClientAuth, GrpcSource, HttpVersion, OAuthGrant, RequestKind, SoapVersion,
    WsFormat,
};

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ContentPatch {
    /// Cannot change. Accepted so that content from `get_request` can be sent back.
    #[schemars(with = "Option<String>")]
    pub kind: Option<RequestKind>,
    pub method: Option<String>,
    pub url: Option<String>,
    pub disabled_params: Option<Vec<PairPatch>>,
    /// Also the metadata of a gRPC request.
    pub headers: Option<Vec<RowPatch>>,
    /// Merged when `type` is the current one, replaced when it differs.
    pub body: Option<BodyPatch>,
    /// Merged when `type` is the current one, replaced when it differs.
    pub auth: Option<AuthPatch>,
    pub settings: Option<SettingsPatch>,
    pub scripts: Option<ScriptsPatch>,
    pub soap: Option<SoapPatch>,
    pub ws: Option<WsPatch>,
    pub subscription: Option<SubscriptionPatch>,
    pub grpc: Option<GrpcPatch>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PairPatch {
    pub name: String,
    pub value: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RowPatch {
    pub name: String,
    pub value: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartPatch {
    pub name: String,
    pub value: Option<String>,
    /// The file sent instead of `value`. Only a path read from this part is accepted: the
    /// user picks files in Papan.
    pub file: Option<String>,
    pub enabled: Option<bool>,
}

// The empty braces make serde reject unknown fields there too.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum BodyPatch {
    None {},
    Json {
        text: Option<String>,
    },
    Xml {
        text: Option<String>,
    },
    Text {
        text: Option<String>,
    },
    Form {
        fields: Option<Vec<RowPatch>>,
    },
    Multipart {
        parts: Option<Vec<PartPatch>>,
    },
    Binary {
        /// Only the path that was read is accepted: the user picks files in Papan.
        file: Option<String>,
    },
    Graphql {
        query: Option<String>,
        variables: Option<String>,
        operation_name: Option<String>,
    },
    /// Made by a newer Papan: only to send back what was read.
    Unsupported {},
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum AuthPatch {
    None {},
    Basic {
        username: Option<String>,
        password: Option<String>,
    },
    Bearer {
        token: Option<String>,
    },
    ApiKey {
        name: Option<String>,
        value: Option<String>,
        /// `header` or `query`.
        #[schemars(with = "Option<String>")]
        placement: Option<ApiKeyPlacement>,
    },
    Digest {
        username: Option<String>,
        password: Option<String>,
    },
    Oauth2 {
        /// `client_credentials` or `authorization_code`.
        #[schemars(with = "Option<String>")]
        grant: Option<OAuthGrant>,
        auth_url: Option<String>,
        token_url: Option<String>,
        client_id: Option<String>,
        client_secret: Option<String>,
        scope: Option<String>,
        /// `basic` or `body`.
        #[schemars(with = "Option<String>")]
        client_auth: Option<ClientAuth>,
        redirect_port: Option<u16>,
    },
    /// Made by a newer Papan: only to send back what was read.
    Unsupported {},
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SettingsPatch {
    pub follow_redirects: Option<bool>,
    /// 0 means no timeout.
    pub timeout_ms: Option<u32>,
    pub verify_tls: Option<bool>,
    /// `auto`, `http1` or `http2`.
    #[schemars(with = "Option<String>")]
    pub http_version: Option<HttpVersion>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScriptsPatch {
    pub enabled: Option<bool>,
    pub pre_request: Option<String>,
    pub post_response: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SoapPatch {
    /// `1.1` or `1.2`.
    #[schemars(with = "Option<String>")]
    pub version: Option<SoapVersion>,
    pub action: Option<String>,
    pub wsdl: Option<WsdlPatch>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WsdlPatch {
    pub url: Option<String>,
    pub file: Option<String>,
    pub service: Option<String>,
    pub port: Option<String>,
    pub operation: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WsPatch {
    pub subprotocols: Option<Vec<String>>,
    pub messages: Option<Vec<MessagePatch>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MessagePatch {
    pub name: String,
    /// `text` (default), `json` or `binary`.
    #[schemars(with = "Option<String>")]
    pub format: Option<WsFormat>,
    pub text: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionPatch {
    pub url: Option<String>,
    pub init_payload: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GrpcPatch {
    /// `protos` or `reflection`.
    #[schemars(with = "Option<String>")]
    pub source: Option<GrpcSource>,
    pub protos: Option<Vec<String>>,
    pub import_paths: Option<Vec<String>>,
    pub service: Option<String>,
    pub method: Option<String>,
    pub message: Option<String>,
    pub deadline_ms: Option<u32>,
}
