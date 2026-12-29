//! Every literal secret below contains `zzs`; nothing read over MCP may contain it.

use tempfile::TempDir;

use super::super::mask_detect::HIDDEN;
use super::super::read;
use crate::store::env_model::{VarEntry, VarTable};
use crate::store::types::{
    ApiKeyPlacement, Auth, Body, ClientAuth, GrpcSettings, KeyValue, OAuthGrant, Pair, Part,
    RequestContent, RequestKind, Scripts, SoapSettings, SubscriptionSettings, WsFormat, WsSettings,
    WsTemplate, WsdlRef,
};
use crate::store::Store;

pub(in crate::mcp) const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ6enMifQ.zzs-signature";
const JSON: &str = r#"{"user":"ann","password":"zzs-json","nested":[{"apiKey":12345,"note":"Bearer zzs-note-literal","client_secret":{"v":"zzs-object"},"token":"{{token}}"}]}"#;

fn rows(pairs: &[(&str, &str)]) -> Vec<KeyValue> {
    let row = |(name, value): &(&str, &str)| KeyValue {
        name: (*name).into(),
        value: (*value).into(),
        enabled: true,
    };
    pairs.iter().map(row).collect()
}

fn headers() -> Vec<KeyValue> {
    rows(&[
        ("Authorization", "Bearer zzs-authorization"),
        ("X-Api-Key", "zzs-api-key"),
        ("X-Client-Secret", "zzs-client-secret"),
        ("Cookie", "sid=zzs-cookie"),
        ("X-Session-Id", "zzs-session"),
        ("X-Credential", "zzs-credential"),
        ("X-Signature", "zzs-signature"),
        ("X-Passwd", "zzs-password"),
        ("X-Trace", JWT),
        ("X-Auth-Token", "Token {{token}}"),
        ("Accept", "application/json"),
    ])
}

const URL_TAIL: &str =
    "user:zzs-userinfo@example.test/p?api_key=zzs-query&page=2&%74oken=zzs-encoded&sig_key={{key}}#access_token=zzs-fragment";

fn url(scheme: &str) -> String {
    format!("{scheme}://{URL_TAIL}")
}

fn base(kind: RequestKind, url: String) -> RequestContent {
    RequestContent {
        method: match kind {
            RequestKind::Ws => "GET".into(),
            _ => "POST".into(),
        },
        url,
        kind,
        headers: headers(),
        ..RequestContent::default()
    }
}

fn scripts() -> Scripts {
    Scripts {
        enabled: true,
        pre_request: "pm.environment.set('token', 'zzs-pre');".into(),
        post_response: format!("const x = '{JWT}';"),
    }
}

fn http(auth: Auth, body: Body) -> (RequestKind, RequestContent) {
    let content = RequestContent {
        auth,
        body,
        scripts: scripts(),
        disabled_params: vec![Pair {
            name: "secret".into(),
            value: "zzs-disabled".into(),
        }],
        ..base(RequestKind::Http, url("https"))
    };
    (RequestKind::Http, content)
}

fn oauth2() -> Auth {
    Auth::Oauth2 {
        grant: OAuthGrant::AuthorizationCode,
        auth_url: url("https"),
        token_url: url("https"),
        client_id: "client".into(),
        client_secret: "zzs-oauth".into(),
        scope: "read".into(),
        client_auth: ClientAuth::Body,
        redirect_port: 0,
    }
}

pub(in crate::mcp) fn http_cases() -> Vec<(RequestKind, RequestContent)> {
    let password = || "zzs-auth-password".to_string();
    let username = || "ann".to_string();
    let fields = rows(&[
        ("password", "zzs-form"),
        ("payload", r#"{"secret":"zzs-form-json"}"#),
        ("page", "2"),
    ]);
    let parts = vec![Part {
        name: "access_token".into(),
        value: "zzs-part".into(),
        file: None,
        enabled: true,
    }];
    vec![
        http(
            Auth::Basic {
                username: username(),
                password: password(),
            },
            Body::Json { text: JSON.into() },
        ),
        http(
            Auth::Digest {
                username: username(),
                password: password(),
            },
            Body::Xml {
                text: "<Password>zzs-xml</Password>".into(),
            },
        ),
        http(
            Auth::Bearer {
                token: "zzs-bearer".into(),
            },
            Body::Text {
                text: "grant_type=password&password=zzs-raw".into(),
            },
        ),
        http(
            Auth::ApiKey {
                name: "X-Key".into(),
                value: "zzs-auth-key".into(),
                placement: ApiKeyPlacement::Header,
            },
            Body::Form { fields },
        ),
        http(oauth2(), Body::Multipart { parts }),
        // Not valid JSON because of the unquoted variable.
        http(
            Auth::None,
            Body::Json {
                text: r#"{"id": {{id}}, "password": "zzs-template-json"}"#.into(),
            },
        ),
        http(
            Auth::None,
            Body::Text {
                text: "see https://ann:zzs-in-text@example.test/".into(),
            },
        ),
    ]
}

pub(in crate::mcp) fn other_cases() -> Vec<(RequestKind, RequestContent)> {
    let graphql = RequestContent {
        body: Body::Graphql {
            query: r#"mutation { login(password: "zzs-gql") }"#.into(),
            variables: JSON.into(),
            operation_name: String::new(),
        },
        subscription: SubscriptionSettings {
            url: url("wss"),
            init_payload: JSON.into(),
        },
        ..base(RequestKind::Graphql, url("https"))
    };
    let soap = RequestContent {
        body: Body::Xml {
            text: format!("<a>{JWT}</a>"),
        },
        soap: SoapSettings {
            action: url("https"),
            wsdl: Some(WsdlRef {
                url: url("https"),
                file: "a.wsdl".into(),
                ..WsdlRef::default()
            }),
            ..SoapSettings::default()
        },
        ..base(RequestKind::Soap, url("https"))
    };
    let message = |name: &str, format, text: &str| WsTemplate {
        name: name.into(),
        format,
        text: text.into(),
    };
    let ws = RequestContent {
        ws: WsSettings {
            subprotocols: vec!["access_token".into(), "zzs-subprotocol".into()],
            messages: vec![
                message("a", WsFormat::Json, JSON),
                message("b", WsFormat::Text, "AUTH zzs-ws-text"),
                message("c", WsFormat::Binary, "zzsbinar"),
            ],
        },
        ..base(RequestKind::Ws, url("wss"))
    };
    let grpc = RequestContent {
        grpc: GrpcSettings {
            message: JSON.into(),
            ..GrpcSettings::default()
        },
        headers: rows(&[("x-session-id", "zzs-metadata"), ("trace", JWT)]),
        ..base(
            RequestKind::Grpc,
            "https://ann:zzs-grpc@example.test".into(),
        )
    };
    vec![
        (RequestKind::Graphql, graphql),
        (RequestKind::Soap, soap),
        (RequestKind::Ws, ws),
        (RequestKind::Grpc, grpc),
    ]
}

fn variables() -> VarTable {
    let entry = |value: &str| VarEntry::new(value.into(), true, false);
    VarTable::from([
        ("API_KEY".into(), entry("zzs-variable")),
        ("jwt".into(), entry(JWT)),
        (
            "base_url".into(),
            entry("https://ann:zzs-base@example.test"),
        ),
        ("auth_ref".into(), entry("Bearer {{token}}")),
        ("host".into(), entry("example.test")),
    ])
}

#[test]
fn no_literal_secret_is_readable() {
    let dir = TempDir::new().unwrap();
    let app = dir.path().join("app");
    let mut store = Store::new(&app).unwrap();
    let id = store
        .create_collection(dir.path(), "Demo")
        .unwrap()
        .collection
        .id;
    let env = store.create_environment(&id, "Dev").unwrap();
    store
        .write_environment_variables(&id, &env, variables())
        .unwrap();
    store.write_collection_variables(&id, variables()).unwrap();

    let mut shown = String::new();
    for (index, (kind, content)) in http_cases().into_iter().chain(other_cases()).enumerate() {
        let path = store
            .create_request(&id, "", &format!("case {index}"), kind)
            .unwrap()
            .path
            .unwrap();
        // Written straight to disk, as a hand-written or cloned file would be.
        let collection = store.collection(&id).unwrap();
        collection.write_request(&path, &content).unwrap();
        let found = read::get_request(&app, &id, &path).unwrap().to_string();
        assert!(!found.contains("zzs"), "case {index}: {found}");
        shown.push_str(&found);
    }
    let listed = read::list_environments(&app, &id).unwrap();
    let found = read::get_environment(&app, &id, &env).unwrap();

    assert!(!listed.to_string().contains("zzs"), "{listed}");
    assert!(!found.to_string().contains("zzs"), "{found}");
    assert_eq!(found["variables"]["API_KEY"]["value"], HIDDEN);
    assert_eq!(found["variables"]["auth_ref"]["value"], "Bearer {{token}}");
    assert_eq!(found["variables"]["host"]["value"], "example.test");
    for visible in [
        "Token {{token}}",
        "application/json",
        "page=2",
        "sig_key={{key}}",
        "ann",
        "<hidden>@example.test",
    ] {
        assert!(shown.contains(visible), "{visible} should stay visible");
    }
}

#[test]
fn a_credential_inside_a_value_is_hidden() {
    for value in [
        "Server=h;User=ann;Password=zzs",
        "host=h password=zzs dbname=x",
        "Server=h;Pwd=zzs",
        "user: ann, password: zzs",
        "jdbc:sqlserver://h:1433;user=ann;password=zzs",
        "https://h https://ann:zzs@other/",
        "https://h/?next=https://ann:zzs@other/",
        "https://h/?next=https%3A%2F%2Fann%3Azzs%40other",
        "https://h/go/https://ann:zzs@other/x",
        "https://h/a;password=zzs/b",
        "https:/ann:zzs@h/",
        "https:///ann:zzs@h/",
        r"https:\\ann:zzs@h/",
        "//ann:zzs@h/",
        r#"{"dsn":"Server=h;Password=zzs"}"#,
    ] {
        let shown = super::plain(value);

        assert!(!shown.contains("zzs"), "{value}: {shown}");
        assert!(shown.contains(HIDDEN), "{value}: {shown}");
    }
    let url = super::url("https://h/a?next=https://ann:zzs@other/&page=2");
    assert_eq!(url, "https://h/a?next=<hidden>&page=2");
}

#[test]
fn ordinary_values_and_references_stay_visible() {
    for value in [
        "keycloak:8080",
        "https://auth:8080/x",
        "https://h/v1/token:refresh",
        "Server=h;Password={{pw}};Port=1",
        "host=h password={{pw}} dbname=x",
        "https://{{u}}:{{p}}@h/a@b",
        "https://{{h}}/a@b",
        r#"form-data; name="key"; filename="x""#,
        "Cookie, Authorization",
        "session:{{id}}",
        "c2VjcmV0a2V5==",
        "ann@example.test",
    ] {
        assert_eq!(super::plain(value), value);
    }
}
