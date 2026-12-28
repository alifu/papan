use super::*;

#[test]
fn ordinary_words_that_contain_a_sensitive_word_do_not_match() {
    for name in [
        "author",
        "Authors",
        "max_tokens",
        "maxTokens",
        "max-tokens",
        "prompt_tokens",
        "completion_tokens",
        "total_tokens",
        "keyword",
        "keywords",
        "book.author",
    ] {
        assert!(!is_sensitive(name), "{name}");
    }
}

#[test]
fn names_that_only_start_like_an_exception_still_match() {
    for name in [
        "authorization",
        "Authorization",
        "auth_token",
        "author_token",
        "authorization_code",
        "max_tokens_secret",
        "x-auth",
        "token",
        "tokens",
        "api_key",
        "keyword_key",
        "author.password",
    ] {
        assert!(is_sensitive(name), "{name}");
    }
}

#[test]
fn an_assignment_to_an_excepted_word_is_not_a_credential() {
    for text in [
        "author = \"Jane Doe\"",
        "<author>Jane Doe</author>",
        "max_tokens=1024",
    ] {
        assert!(!has_credential(text, Syntax::Data), "{text}");
    }
}

#[test]
fn an_excepted_word_as_the_value_of_a_secret_is_still_a_credential() {
    for text in ["password = \"author\"", "auth_token=max_tokens"] {
        assert!(has_credential(text, Syntax::Data), "{text}");
    }
}

#[test]
fn pwd_and_passphrase_name_a_secret() {
    for name in ["pwd", "DB_PWD", "passphrase", "key-passphrase"] {
        assert!(is_sensitive(name), "{name}");
    }
}

#[test]
fn well_known_token_prefixes_are_tokens() {
    // Joined at run time so that no secret scanner takes them for real keys.
    for (prefix, rest) in [
        ("sk_live_", "zzs0123456789"),
        ("rk_test_", "zzs0123456789"),
        ("sk-", "proj-zzs0123456789abc"),
        ("ghp_", "zzs0123456789abcdef"),
        ("github_pat_", "zzs0123456789abcdef"),
        ("glpat-", "zzs0123456789abcdef"),
        ("xoxb-", "zzs0123456789"),
        ("AKIA", "ZZS0123456789ABC"),
        ("ASIA", "ZZS0123456789ABC"),
    ] {
        assert!(is_token_like(&format!("a {prefix}{rest}.")), "{prefix}");
    }
    for text in [
        "{{sk_live_payments_key}}",
        "task-management-service-staging",
        "AKIA",
        "sk_live_",
    ] {
        assert!(!is_token_like(text), "{text}");
    }
}

#[test]
fn userinfo_is_found_after_any_slashes() {
    for text in [
        "https:/u:pw@h",
        "https://u:pw@h",
        "see https:///u:pw@h/a",
        r"https:\\u:pw@h",
        r"https:\/u:pw@h",
        "https:/\t/u:pw@h",
        "https://{{u}}:pw@h",
    ] {
        assert!(has_userinfo(text), "{text}");
    }
    for text in [
        "https://h/a@b",
        "https://{{h}}/a@b",
        "https://{{u}}:{{p}}@h",
        "https:/h/a@b",
        "mail ann@example.test",
    ] {
        assert!(!has_userinfo(text), "{text}");
    }
}
