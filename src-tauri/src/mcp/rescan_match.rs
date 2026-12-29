//! What identifies a request of each kind, and how it fits a scanned endpoint (plan 14b,
//! "Re-scan"). Reads masked content only, so a match never confirms a guessed secret.

use std::collections::BTreeSet;

use super::mask_detect::HIDDEN;
use super::rescan::Endpoint;
use super::rescan_graphql::{selected, Operation, OperationType};
use super::rescan_path::Route;
use crate::store::types::{Body, RequestContent, RequestKind};
use crate::vars::template::names;

const NO_PATH: &str = "It has no URL path, or one variable holds the whole URL.";
const NO_OPERATION: &str =
    "Its GraphQL operation is hidden, empty, unclear or cannot be read. Check it by hand.";
const FRAGMENT: &str = "Its fields come from a GraphQL fragment, which is not followed.";
const NO_SOAP_NAME: &str = "It has no SOAP action and no WSDL operation.";
const NO_GRPC_METHOD: &str = "It has no gRPC service or method.";
const UNCLEAR_PART: &str = "A part that identifies it is hidden or a variable. Check it by hand.";

const PARAMETER: &str = "A fixed part of one path could be a parameter value of the other.";
const PREFIX: &str = "The paths differ only by a leading part, which the base URL may hold.";
const OTHER_METHOD: &str =
    "The route exists with another method; HEAD and OPTIONS are often answered without own code.";
const SOME_FIELDS: &str = "Only some of its root fields were found.";
const OPERATION_NAME: &str = "Only its operation name is the same as the field.";
const SOAP_NAME: &str = "The SOAP action or the operation is the same, but not both.";
const PACKAGE: &str = "The gRPC method is the same, but one service has no or a shorter package.";
const SEVERAL_ENDPOINTS: &str = "Several endpoints fit this request.";

/// Methods that a framework often answers by itself.
const IMPLIED_METHODS: [&str; 2] = ["HEAD", "OPTIONS"];

/// What identifies a saved request.
#[derive(Debug)]
pub(super) enum Call {
    Http { method: String, route: Route },
    Ws { route: Route },
    Graphql(Operation),
    Soap { action: String, operation: String },
    Grpc { service: String, method: String },
}

/// How a request fits the scanned endpoints, by their position.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Fit {
    Exact(Vec<usize>),
    Possible(&'static str, Vec<usize>),
    None,
    Unknown(&'static str),
}

/// The endpoints that a request matches exactly, with the base of its URL.
pub(super) type Taken = BTreeSet<(usize, String)>;

impl Call {
    /// `masked` is the content as the read tools show it. The error says why it cannot be compared.
    pub fn read(masked: &RequestContent) -> Result<Self, &'static str> {
        let route = || Route::saved(&masked.url).ok_or(NO_PATH);
        match masked.kind {
            RequestKind::Http => Ok(Self::Http {
                method: masked.method.clone(),
                route: route()?,
            }),
            RequestKind::Ws => Ok(Self::Ws { route: route()? }),
            RequestKind::Graphql => match &masked.body {
                Body::Graphql {
                    query,
                    operation_name,
                    ..
                } if query != HIDDEN => selected(query, operation_name)
                    .map(Self::Graphql)
                    .ok_or(NO_OPERATION),
                _ => Err(NO_OPERATION),
            },
            RequestKind::Soap => {
                let action = clean_action(&masked.soap.action).to_string();
                let wsdl = masked.soap.wsdl.as_ref();
                let operation = wsdl.map_or("", |wsdl| wsdl.operation.trim()).to_string();
                if action.is_empty() && operation.is_empty() {
                    return Err(NO_SOAP_NAME);
                }
                Ok(Self::Soap { action, operation })
            }
            RequestKind::Grpc => {
                let service = masked.grpc.service.trim().to_string();
                let method = masked.grpc.method.trim().to_string();
                if service.is_empty() || method.is_empty() {
                    return Err(NO_GRPC_METHOD);
                }
                Ok(Self::Grpc { service, method })
            }
        }
    }

    fn origin(&self) -> &str {
        match self {
            Self::Http { route, .. } | Self::Ws { route } => &route.origin,
            _ => "",
        }
    }

    /// Adds what this request matches exactly to `taken`.
    pub fn take(&self, targets: &[Target], taken: &mut Taken) {
        let origin = self.origin();
        taken.extend(positions(targets, |t| self.is_exact(t)).map(|at| (at, origin.to_string())));
    }

    pub fn fit(&self, targets: &[Target], taken: &Taken, masked: &RequestContent) -> Fit {
        let exact: Vec<usize> = positions(targets, |target| self.is_exact(target)).collect();
        if let Self::Graphql(operation) = self {
            return fit_operation(operation, targets, exact);
        }
        if exact.len() > 1 {
            return Fit::Possible(SEVERAL_ENDPOINTS, exact);
        }
        if !exact.is_empty() {
            return Fit::Exact(exact);
        }
        for reason in [PARAMETER, OTHER_METHOD, SOAP_NAME, PACKAGE, PREFIX] {
            let possible: Vec<usize> = positions(targets, |t| self.could_be(t, reason))
                // With the same base, that request shows that the leading part is not missing.
                .filter(|at| reason != PREFIX || !taken.contains(&(*at, self.origin().into())))
                .collect();
            if !possible.is_empty() {
                return Fit::Possible(reason, possible);
            }
        }
        if self.is_unclear(masked) {
            return Fit::Unknown(UNCLEAR_PART);
        }
        Fit::None
    }

    /// Whether a hidden part or a variable could be what makes this request fit nothing.
    fn is_unclear(&self, masked: &RequestContent) -> bool {
        match self {
            Self::Http { .. } | Self::Ws { .. } => masked.url.contains(HIDDEN),
            Self::Graphql(_) => false,
            Self::Soap {
                action: a,
                operation: b,
            }
            | Self::Grpc {
                service: a,
                method: b,
            } => [a, b]
                .iter()
                .any(|text| text.contains(HIDDEN) || !names(text).is_empty()),
        }
    }

    fn is_exact(&self, target: &Target) -> bool {
        match (self, target) {
            (Self::Http { method, route }, Target::Http { method: of, path }) => {
                is_method(of.as_deref(), method) && route.is_same(path)
            }
            (Self::Ws { route }, Target::Ws { path }) => route.is_same(path),
            (Self::Graphql(asked), Target::Graphql { operation, field }) => {
                asked.kind == *operation && asked.fields.contains(field)
            }
            (
                Self::Soap { action, operation },
                Target::Soap {
                    action: a,
                    operation: o,
                },
            ) => {
                let same_operation = !o.is_empty() && operation == o;
                if action.is_empty() || a.is_empty() {
                    same_operation
                } else {
                    action == a && (same_operation || operation.is_empty() || o.is_empty())
                }
            }
            (
                Self::Grpc { service, method },
                Target::Grpc {
                    service: s,
                    method: m,
                },
            ) => service == s && method == m,
            _ => false,
        }
    }

    /// Whether `reason` holds between the two.
    fn could_be(&self, target: &Target, reason: &str) -> bool {
        match (self, target) {
            (Self::Http { method, route }, Target::Http { method: of, path }) => {
                let same_method = is_method(of.as_deref(), method);
                match reason {
                    PARAMETER => same_method && route.could_be(path),
                    PREFIX => same_method && route.differs_by_prefix(path),
                    OTHER_METHOD => is_implied(method) && route.could_be(path),
                    _ => false,
                }
            }
            (Self::Ws { route }, Target::Ws { path }) => match reason {
                PARAMETER => route.could_be(path),
                PREFIX => route.differs_by_prefix(path),
                _ => false,
            },
            (
                Self::Soap { action, operation },
                Target::Soap {
                    action: a,
                    operation: o,
                },
            ) => {
                reason == SOAP_NAME
                    && ((!action.is_empty() && action == a)
                        || soap_name(action, operation) == soap_name(a, o))
            }
            (
                Self::Grpc { service, method },
                Target::Grpc {
                    service: s,
                    method: m,
                },
            ) => reason == PACKAGE && method == m && (ends_in(service, s) || ends_in(s, service)),
            _ => false,
        }
    }
}

/// A scanned endpoint, ready to compare. Equal ones are the same endpoint sent twice.
#[derive(Debug)]
pub(super) enum Target {
    Http {
        method: Option<String>,
        path: Route,
    },
    Ws {
        path: Route,
    },
    Graphql {
        operation: OperationType,
        field: String,
    },
    Soap {
        action: String,
        operation: String,
    },
    Grpc {
        service: String,
        method: String,
    },
}

impl Target {
    /// The error says what is wrong with the endpoint.
    pub fn read(endpoint: &Endpoint) -> Result<Self, &'static str> {
        let route = |path: &str| {
            Route::scanned(path).ok_or(
                "`path` must be a route such as /users/{id}, without scheme, host or base URL variable.",
            )
        };
        let text = |value: &str| value.trim().to_string();
        match endpoint {
            Endpoint::Http { method, path } => Ok(Self::Http {
                method: method.as_deref().map(text),
                path: route(path)?,
            }),
            Endpoint::Ws { path } => Ok(Self::Ws { path: route(path)? }),
            Endpoint::Graphql { operation, field } if !field.trim().is_empty() => {
                Ok(Self::Graphql {
                    operation: *operation,
                    field: text(field),
                })
            }
            Endpoint::Graphql { .. } => Err("`field` is empty."),
            Endpoint::Soap { action, operation } => {
                let action = clean_action(action.as_deref().unwrap_or_default()).to_string();
                let operation = text(operation.as_deref().unwrap_or_default());
                if action.is_empty() && operation.is_empty() {
                    return Err("`action` or `operation` is needed.");
                }
                Ok(Self::Soap { action, operation })
            }
            Endpoint::Grpc { service, method } => {
                let service = service.trim().trim_start_matches('.').to_string();
                let method = text(method);
                if service.is_empty() || method.is_empty() {
                    return Err("`service` and `method` are needed.");
                }
                Ok(Self::Grpc { service, method })
            }
        }
    }

    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Http { method: a, path: p }, Self::Http { method: b, path: q }) => {
                let upper = |m: &Option<String>| m.as_ref().map(|m| m.to_ascii_uppercase());
                upper(a) == upper(b) && p.is_same(q)
            }
            (Self::Ws { path: p }, Self::Ws { path: q }) => p.is_same(q),
            (
                Self::Graphql {
                    operation: a,
                    field: f,
                },
                Self::Graphql {
                    operation: b,
                    field: g,
                },
            ) => a == b && f == g,
            (
                Self::Soap {
                    action: a,
                    operation: o,
                },
                Self::Soap {
                    action: b,
                    operation: p,
                },
            )
            | (
                Self::Grpc {
                    service: a,
                    method: o,
                },
                Self::Grpc {
                    service: b,
                    method: p,
                },
            ) => a == b && o == p,
            _ => false,
        }
    }
}

fn positions<'a>(
    targets: &'a [Target],
    fits: impl Fn(&Target) -> bool + 'a,
) -> impl Iterator<Item = usize> + 'a {
    let all = targets.iter().enumerate();
    all.filter(move |(_, target)| fits(target))
        .map(|(at, _)| at)
}

fn is_method(scanned: Option<&str>, saved: &str) -> bool {
    scanned.is_none_or(|method| method.eq_ignore_ascii_case(saved))
}

fn is_implied(method: &str) -> bool {
    let mut implied = IMPLIED_METHODS.iter();
    implied.any(|known| known.eq_ignore_ascii_case(method))
}

/// The SOAPAction header value may be quoted.
fn clean_action(action: &str) -> &str {
    action.trim().trim_matches('"')
}

/// The operation, or else the last part of an action such as `http://t.test/Add`.
fn soap_name<'a>(action: &'a str, operation: &'a str) -> &'a str {
    if !operation.is_empty() {
        return operation;
    }
    action.rsplit(['/', '#', ':']).next().unwrap_or_default()
}

/// Whether `name` is `short` with a package before it.
fn ends_in(name: &str, short: &str) -> bool {
    name.strip_suffix(short)
        .is_some_and(|package| package.ends_with('.'))
}

/// `found` are the endpoints of its root fields.
fn fit_operation(operation: &Operation, targets: &[Target], found: Vec<usize>) -> Fit {
    let is_found = |field: &String| {
        found
            .iter()
            .any(|at| matches!(&targets[*at], Target::Graphql { field: f, .. } if f == field))
    };
    if !found.is_empty() {
        return if operation.fields.iter().all(is_found) {
            Fit::Exact(found)
        } else {
            Fit::Possible(SOME_FIELDS, found)
        };
    }
    let named: Vec<usize> = positions(targets, |target| {
        matches!(target, Target::Graphql { operation: kind, field }
            if *kind == operation.kind && field.eq_ignore_ascii_case(&operation.name))
    })
    .collect();
    if !named.is_empty() {
        Fit::Possible(OPERATION_NAME, named)
    } else if operation.has_fragment {
        Fit::Unknown(FRAGMENT)
    } else if operation.fields.is_empty() {
        Fit::Unknown(NO_OPERATION)
    } else {
        Fit::None
    }
}
