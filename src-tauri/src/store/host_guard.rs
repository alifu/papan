//! Whether an edit still sends a request to the same place, so a literal secret kept in it
//! cannot be sent elsewhere (plan 14b, "Host guard").

use super::types::{Auth, RequestContent};
use crate::vars::template::{tokens, Segment};

const SLASHES: [char; 2] = ['/', '\\'];
/// Not `\`: parsers disagree on whether it ends the host, so it stays part of it.
const TARGET_ENDS: [char; 3] = ['/', '?', '#'];

/// The part of every URL of the request that decides where it goes, as typed.
pub(crate) fn targets(content: &RequestContent) -> Vec<String> {
    let mut urls = vec![&content.url, &content.subscription.url];
    urls.push(wsdl_url(content));
    if let Auth::Oauth2 {
        auth_url,
        token_url,
        ..
    } = &content.auth
    {
        urls.extend([auth_url, token_url]);
    }
    urls.into_iter()
        .map(|url| target(&as_parsed(url)).to_string())
        .collect()
}

/// Whether the scheme, host and port of every URL of the request are the same in both.
pub(crate) fn same_hosts(a: &RequestContent, b: &RequestContent) -> bool {
    same_target(&a.url, &b.url)
        && same_target(&a.subscription.url, &b.subscription.url)
        && same_target(wsdl_url(a), wsdl_url(b))
        && same_oauth_hosts(&a.auth, &b.auth)
}

fn wsdl_url(content: &RequestContent) -> &String {
    static NONE: String = String::new();
    content.soap.wsdl.as_ref().map_or(&NONE, |wsdl| &wsdl.url)
}

/// Another auth type has no OAuth URL to compare; its secret is not carried over anyway.
fn same_oauth_hosts(a: &Auth, b: &Auth) -> bool {
    match (a, b) {
        (
            Auth::Oauth2 {
                auth_url: auth_a,
                token_url: token_a,
                ..
            },
            Auth::Oauth2 {
                auth_url: auth_b,
                token_url: token_b,
                ..
            },
        ) => same_target(auth_a, auth_b) && same_target(token_a, token_b),
        _ => true,
    }
}

/// Compared as text because `{{var}}` hosts cannot be parsed. Two spellings of one host
/// count as different, which only costs typing the secret again.
fn same_target(a: &str, b: &str) -> bool {
    let (a, b) = (as_parsed(a), as_parsed(b));
    target(&a) == target(&b)
}

/// URL parsers skip surrounding spaces, and tabs and line breaks anywhere.
pub(crate) fn as_parsed(url: &str) -> String {
    url.trim().replace(['\t', '\r', '\n'], "")
}

/// Everything before the path, query or fragment: scheme, userinfo, host and port.
/// Any number of slashes may lead to the host, as in `https:/host` and `https:///host`.
pub(crate) fn target(url: &str) -> &str {
    let first = target_end(url, 0);
    let (head, rest) = url.split_at(first);
    let slashes = rest.len() - rest.trim_start_matches(SLASHES).len();
    let before_host =
        slashes > 1 || (slashes == 1 && (head.is_empty() || head.ends_with([':', '\\'])));
    let end = if before_host {
        target_end(url, first + slashes)
    } else {
        first
    };
    &url[..end]
}

/// The first delimiter at or after `from` that is not inside a `{{var}}`.
fn target_end(url: &str, from: usize) -> usize {
    let mut literal_start = from;
    for segment in tokens(&url[from..]) {
        match segment {
            Segment::Literal(text) => match text.find(TARGET_ENDS) {
                Some(at) => return literal_start + at,
                None => literal_start += text.len(),
            },
            Segment::Var { range, .. } => literal_start = from + range.end,
            Segment::Escape => literal_start += "\\{{".len(),
        }
    }
    url.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::types::{SoapSettings, SubscriptionSettings, WsdlRef};

    #[test]
    fn path_query_and_fragment_edits_keep_the_target() {
        for (a, b) in [
            ("https://h/a", "https://h/b/c"),
            ("https://h", "https://h/a"),
            ("https://h/a", "https://h?x=https://evil/"),
            ("https://h//a", "https://h//b#c"),
            ("h:8080/a", " h:8080/b"),
            ("{{base}}/a", "{{base}}/b?c=1"),
            ("https://{{h}}:{{p}}/a", "https://{{h}}:{{p}}/b"),
            ("", ""),
        ] {
            assert!(same_target(a, b), "{a} -> {b}");
        }
    }

    #[test]
    fn a_changed_scheme_host_or_port_is_another_target() {
        for (a, b) in [
            ("https://h/a", "http://h/a"),
            ("https://h/a", "https://evil/a"),
            ("https://h/a", "https://h:8443/a"),
            ("https://h/a", "https://h.evil/a"),
            ("https://h/a", "https://h@evil/a"),
            ("https://h/a", "https://h\\@evil/a"),
            ("https:/h/a", "https:/evil/a"),
            ("https:///h/a", "https:///evil/a"),
            ("https:\\\\h/a", "https:\\\\evil/a"),
            ("https:\\/h/a", "https:\\/evil/a"),
            ("https:/\t/h/a", "https:/\t/evil/a"),
            ("//h/a", "//evil/a"),
            ("{{base}}/a", "{{other}}/a"),
            ("{{base}}/a", "{{base}}.evil/a"),
            ("{{a/b}}/x", "{{a/c}}/x"),
            ("{{scheme}}//h/a", "{{scheme}}//evil/a"),
            ("https://{{h}}/a", "https://{{evil}}/a"),
            ("", "https://evil"),
        ] {
            assert!(!same_target(a, b), "{a} -> {b}");
        }
    }

    #[test]
    fn a_changed_wsdl_host_is_noticed() {
        let with_wsdl = |url: &str| RequestContent {
            soap: SoapSettings {
                wsdl: Some(WsdlRef {
                    url: url.into(),
                    ..WsdlRef::default()
                }),
                ..SoapSettings::default()
            },
            ..RequestContent::new("POST", "https://h")
        };

        assert!(same_hosts(
            &with_wsdl("https://h/a"),
            &with_wsdl("https://h/b")
        ));
        assert!(!same_hosts(
            &with_wsdl("https://h/a"),
            &with_wsdl("https://evil/a")
        ));
        assert!(!same_hosts(
            &RequestContent::new("POST", "https://h"),
            &with_wsdl("https://evil")
        ));
    }

    #[test]
    fn a_changed_subscription_host_is_noticed() {
        let with_subscription = |url: &str| RequestContent {
            subscription: SubscriptionSettings {
                url: url.into(),
                ..SubscriptionSettings::default()
            },
            ..RequestContent::new("POST", "https://h")
        };

        assert!(same_hosts(
            &with_subscription("wss://h/a"),
            &with_subscription("wss://h/b")
        ));
        assert!(!same_hosts(
            &with_subscription(""),
            &with_subscription("wss://evil")
        ));
    }
}
