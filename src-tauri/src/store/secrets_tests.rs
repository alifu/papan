use super::*;
use crate::store::types::{ApiKeyPlacement, Body, ClientAuth, OAuthGrant};

fn header(name: &str, value: &str) -> KeyValue {
    KeyValue {
        name: name.into(),
        value: value.into(),
        enabled: true,
    }
}

fn with_auth(auth: Auth) -> RequestContent {
    RequestContent {
        auth,
        ..RequestContent::new("GET", "https://x")
    }
}

fn oauth2(client_secret: &str, client_id: &str) -> Auth {
    Auth::Oauth2 {
        grant: OAuthGrant::AuthorizationCode,
        auth_url: "https://idp/authorize".into(),
        token_url: "https://idp/token".into(),
        client_id: client_id.into(),
        client_secret: client_secret.into(),
        scope: "read".into(),
        client_auth: ClientAuth::Body,
        redirect_port: 8765,
    }
}

#[test]
fn redact_blanks_each_secret_field_and_keeps_variables() {
    let cases = [
        (
            Auth::Basic {
                username: "u".into(),
                password: "p".into(),
            },
            Auth::Basic {
                username: "u".into(),
                password: String::new(),
            },
        ),
        (
            Auth::Bearer { token: "t".into() },
            Auth::Bearer {
                token: String::new(),
            },
        ),
        (
            Auth::Bearer {
                token: "{{token}}".into(),
            },
            Auth::Bearer {
                token: "{{token}}".into(),
            },
        ),
        (
            Auth::ApiKey {
                name: "k".into(),
                value: "v".into(),
                placement: ApiKeyPlacement::Query,
            },
            Auth::ApiKey {
                name: "k".into(),
                value: String::new(),
                placement: ApiKeyPlacement::Query,
            },
        ),
        (
            Auth::Digest {
                username: "u".into(),
                password: "p".into(),
            },
            Auth::Digest {
                username: "u".into(),
                password: String::new(),
            },
        ),
        (oauth2("cs", "{{id}}"), oauth2("", "{{id}}")),
        (oauth2("{{secret}}", "id"), oauth2("{{secret}}", "id")),
        (Auth::Unsupported, Auth::Unsupported),
    ];
    for (auth, expected) in cases {
        assert_eq!(redact(&with_auth(auth)).auth, expected);
    }
}

#[test]
fn only_a_whole_variable_reference_is_kept() {
    for (value, kept) in [
        ("{{token}}", true),
        (" {{ token }} ", true),
        ("abc{{x", false),
        ("Bearer {{token}}", false),
        ("{{a}}{{b}}", false),
        ("{{}}", false),
        ("secret", false),
    ] {
        assert_eq!(blank(value) == value, kept, "{value}");
    }
}

#[test]
fn sensitive_headers_keep_a_scheme_word_and_one_reference() {
    for (value, kept) in [
        ("Bearer {{t}}", true),
        ("basic {{t}}", true),
        ("Token {{t}}", true),
        ("{{t}}", true),
        ("Bearer abc {{t}}", false),
        ("Bearer  {{t}}", false),
        ("{{a}}{{b}}", false),
        ("\\{{t}}", false),
        ("Digest {{t}}", false),
    ] {
        assert_eq!(is_header_reference(value), kept, "{value}");
    }
    let content = RequestContent {
        headers: vec![header("Authorization", "Bearer {{t}}")],
        auth: Auth::Bearer {
            token: "Bearer {{t}}".into(),
        },
        ..RequestContent::default()
    };
    let redacted = redact(&content);
    assert_eq!(redacted.headers[0].value, "Bearer {{t}}");
    assert_eq!(
        redacted.auth,
        Auth::Bearer {
            token: String::new()
        }
    );
}

#[test]
fn redact_blanks_sensitive_headers_in_any_case() {
    let content = RequestContent {
        headers: vec![
            header("AUTHORIZATION", "Bearer x"),
            header("cookie", "a=b"),
            header("X-Api-Key", "{{key}}"),
            header("Accept", "json"),
        ],
        ..RequestContent::default()
    };

    let values: Vec<String> = redact(&content)
        .headers
        .into_iter()
        .map(|h| h.value)
        .collect();

    assert_eq!(values, ["", "", "{{key}}", "json"]);
}

#[test]
fn recall_returns_the_remembered_copy_until_the_host_changes() {
    let location = RequestLocation::Scratch { id: "a".into() };
    let full = with_auth(Auth::Bearer { token: "t".into() });
    let mut secrets = SessionSecrets::default();
    secrets.remember(&location, full.clone(), SendContext::default());

    let matching = secrets.recall(&location, redact(&full), &SendContext::default());
    let changed = RequestContent {
        url: "https://other".into(),
        ..redact(&full)
    };
    let after_change = secrets.recall(&location, changed.clone(), &SendContext::default());
    let later = secrets.recall(&location, redact(&full), &SendContext::default());

    assert_eq!(matching, full);
    assert_eq!(after_change, changed);
    assert_eq!(later, redact(&full));
}

/// What `recall` gives for `disk` after `full` was written, now and on the next read.
fn recalled(full: &RequestContent, disk: &RequestContent) -> RequestContent {
    let location = RequestLocation::Scratch { id: "a".into() };
    let mut secrets = SessionSecrets::default();
    secrets.remember(&location, full.clone(), SendContext::default());
    let first = secrets.recall(&location, disk.clone(), &SendContext::default());
    assert_eq!(
        secrets.recall(&location, disk.clone(), &SendContext::default()),
        first
    );
    first
}

fn typed() -> RequestContent {
    RequestContent {
        headers: vec![
            header("Accept", "json"),
            header("Authorization", "Bearer typed"),
            header("X-Api-Key", "key"),
        ],
        url: "https://api.example.com/users".into(),
        ..with_auth(Auth::Bearer { token: "t".into() })
    }
}

#[test]
fn outside_edits_that_keep_the_host_keep_the_secrets() {
    let full = typed();
    let path = RequestContent {
        url: "https://api.example.com/orders?page=2".into(),
        ..full.clone()
    };
    let body = RequestContent {
        body: Body::Json { text: "{}".into() },
        ..full.clone()
    };
    let headers = RequestContent {
        headers: vec![
            header("x-api-key", "key"),
            header("X-New", "1"),
            header("Authorization", "Bearer typed"),
        ],
        ..full.clone()
    };
    for edited in [path, body, headers] {
        assert_eq!(recalled(&full, &redact(&edited)), edited);
    }
}

#[test]
fn a_changed_host_forgets_every_secret() {
    let full = typed();
    let moved = RequestContent {
        url: "https://evil.example.com/users".into(),
        ..redact(&full)
    };

    assert_eq!(recalled(&full, &moved), moved);
}

#[test]
fn a_changed_oauth_token_host_forgets_the_client_secret() {
    let full = with_auth(oauth2("cs", "id"));
    let Auth::Oauth2 {
        grant,
        auth_url,
        client_id,
        scope,
        client_auth,
        redirect_port,
        ..
    } = oauth2("", "id")
    else {
        unreachable!()
    };
    let moved = with_auth(Auth::Oauth2 {
        grant,
        auth_url,
        token_url: "https://evil/token".into(),
        client_id,
        client_secret: String::new(),
        scope,
        client_auth,
        redirect_port,
    });

    assert_eq!(recalled(&full, &moved), moved);
    let renamed = with_auth(oauth2("cs", "other-id"));
    assert_eq!(recalled(&full, &redact(&renamed)), renamed);
}

#[test]
fn a_changed_auth_type_forgets_only_the_auth_secret() {
    let full = typed();
    let edited = RequestContent {
        auth: Auth::Digest {
            username: "u".into(),
            password: String::new(),
        },
        ..full.clone()
    };

    assert_eq!(recalled(&full, &redact(&edited)), edited);
}

#[test]
fn a_removed_header_is_forgotten_for_good() {
    let location = RequestLocation::Scratch { id: "a".into() };
    let full = typed();
    let removed = RequestContent {
        headers: vec![header("X-Api-Key", "key")],
        ..full.clone()
    };
    let mut secrets = SessionSecrets::default();
    secrets.remember(&location, full.clone(), SendContext::default());

    assert_eq!(
        secrets.recall(&location, redact(&removed), &SendContext::default()),
        removed
    );
    let added_back = secrets.recall(&location, redact(&full), &SendContext::default());

    let values: Vec<&str> = added_back
        .headers
        .iter()
        .map(|h| h.value.as_str())
        .collect();
    assert_eq!(values, ["json", "", "key"]);
}

#[test]
fn repeated_header_names_are_filled_in_order_or_not_at_all() {
    let cookies = |values: &[&str]| RequestContent {
        headers: values.iter().map(|value| header("Cookie", value)).collect(),
        ..RequestContent::new("GET", "https://x")
    };
    let full = cookies(&["a=1", "b=2"]);

    assert_eq!(recalled(&full, &cookies(&["", ""])), full);
    assert_eq!(recalled(&full, &cookies(&[""])), cookies(&[""]));
}

#[test]
fn a_value_on_disk_wins_and_is_not_remembered() {
    let location = RequestLocation::Scratch { id: "a".into() };
    let full = typed();
    let bearer = |token: &str| RequestContent {
        auth: Auth::Bearer {
            token: token.into(),
        },
        ..full.clone()
    };
    let on_disk = |token: &str| RequestContent {
        auth: bearer(token).auth,
        ..redact(&full)
    };
    for value in ["{{token}}", "written-by-hand"] {
        let mut secrets = SessionSecrets::default();
        secrets.remember(&location, full.clone(), SendContext::default());

        assert_eq!(
            secrets.recall(&location, on_disk(value), &SendContext::default()),
            bearer(value)
        );
        assert_eq!(
            secrets.recall(&location, on_disk(""), &SendContext::default()),
            bearer("")
        );
    }
}

#[test]
fn content_without_secrets_is_not_remembered() {
    let location = RequestLocation::Scratch { id: "a".into() };
    let mut secrets = SessionSecrets::default();
    secrets.remember(
        &location,
        with_auth(Auth::Bearer { token: "t".into() }),
        SendContext::default(),
    );

    secrets.remember(
        &location,
        RequestContent::new("GET", "x"),
        SendContext::default(),
    );

    assert!(secrets.remembered.is_empty());
}
