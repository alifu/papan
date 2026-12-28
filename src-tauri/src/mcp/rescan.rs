//! Compares the endpoints that an assistant found in the code with a collection (plan 14b,
//! "Re-scan"). Reads only: what is no longer found is reported, never deleted.

use std::path::Path;

use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};

use super::mask;
use super::rescan_graphql::OperationType;
use super::rescan_match::{Call, Fit, Taken, Target};
use crate::error::AppError;
use crate::store::types::{NodeKind, RequestContent, RequestKind, RequestLocation, TreeNode};
use crate::store::Store;

const MAX_ENDPOINTS: usize = 5000;

const NOT_SCANNED: &str = "Its kind is not in `kinds`.";
const UNREADABLE: &str = "The file cannot be read.";
const SEVERAL_REQUESTS: &str = "Several requests call this endpoint.";
const REMOVAL_NOTE: &str = "Show the not_found list to the user. Do not delete any of these requests without their approval.";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CompareEndpointsArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// The kinds you scanned the whole code for: `http`, `graphql`, `soap`, `ws`, `grpc`.
    /// Requests of other kinds are not compared.
    #[schemars(with = "Vec<String>")]
    kinds: Vec<RequestKind>,
    /// Every endpoint of these kinds that the code has now.
    endpoints: Vec<Endpoint>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Endpoint {
    Http {
        /// Leave out for a route that takes any method.
        method: Option<String>,
        /// The full route, with the prefixes of its routers but without what the base URL
        /// variable already holds. Any parameter syntax: `/users/{id}`, `/users/:id`. Send a
        /// route with an optional part once with and once without it.
        path: String,
    },
    /// One root field of the schema, not a client's operation name.
    Graphql {
        operation: OperationType,
        field: String,
    },
    /// The SOAPAction, the operation name, or better both.
    Soap {
        action: Option<String>,
        operation: Option<String>,
    },
    Ws {
        /// As for http.
        path: String,
    },
    Grpc {
        /// With its package, such as `greeter.v1.Greeter`.
        service: String,
        method: String,
    },
}

impl Endpoint {
    fn kind(&self) -> RequestKind {
        match self {
            Self::Http { .. } => RequestKind::Http,
            Self::Graphql { .. } => RequestKind::Graphql,
            Self::Soap { .. } => RequestKind::Soap,
            Self::Ws { .. } => RequestKind::Ws,
            Self::Grpc { .. } => RequestKind::Grpc,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Http { method, path } => format!("{} {path}", method.as_deref().unwrap_or("ANY")),
            Self::Graphql { operation, field } => format!("{} {field}", operation.word()),
            Self::Soap { action, operation } => {
                let parts = [operation.as_deref(), action.as_deref()];
                joined(&parts.map(Option::unwrap_or_default))
            }
            Self::Ws { path } => path.clone(),
            Self::Grpc { service, method } => format!("{service}/{method}"),
        }
    }

    fn shown(&self) -> Value {
        json!({ "kind": self.kind(), "call": self.label() })
    }
}

fn joined(parts: &[&str]) -> String {
    let filled: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    filled.join(" ")
}

/// A request that can be compared, with its content as the read tools show it.
struct Saved {
    path: String,
    name: String,
    content: RequestContent,
    call: Call,
}

impl Saved {
    fn label(&self) -> String {
        match &self.call {
            Call::Http { method, .. } => format!("{method} {}", self.content.url),
            Call::Ws { .. } => self.content.url.clone(),
            Call::Graphql(operation) => {
                let fields = operation.fields.join(", ");
                joined(&[
                    operation.kind.word(),
                    &operation.name,
                    &format!("{{ {fields} }}"),
                ])
            }
            Call::Soap { action, operation } => joined(&[operation, action]),
            Call::Grpc { service, method } => format!("{service}/{method}"),
        }
    }

    fn shown(&self) -> Value {
        json!({
            "path": self.path,
            "name": self.name,
            "kind": self.content.kind,
            "call": self.label(),
        })
    }
}

fn leaves<'a>(nodes: &'a [TreeNode], found: &mut Vec<&'a TreeNode>) {
    for node in nodes {
        if node.kind != NodeKind::Folder {
            found.push(node);
        }
        leaves(&node.children, found);
    }
}

fn read(store: &mut Store, id: &str, node: &TreeNode) -> Result<Saved, &'static str> {
    let location = RequestLocation::Collection {
        collection_id: id.to_string(),
        path: node.path.clone(),
    };
    let doc = store.read_request(&location).map_err(|_| UNREADABLE)?;
    let content = mask::content(&doc.content);
    Ok(Saved {
        path: node.path.clone(),
        name: doc.name,
        call: Call::read(&content)?,
        content,
    })
}

/// The endpoints without repeats, and how to compare them.
fn targets(args: &CompareEndpointsArgs) -> Result<(Vec<&Endpoint>, Vec<Target>), AppError> {
    if args.endpoints.len() > MAX_ENDPOINTS {
        let message = format!("At most {MAX_ENDPOINTS} endpoints can be compared at a time.");
        return Err(AppError::invalid_input(message));
    }
    let mut kept = Vec::new();
    let mut targets: Vec<Target> = Vec::new();
    for (at, endpoint) in args.endpoints.iter().enumerate() {
        let refused = |reason: &str| AppError::invalid_input(format!("endpoints[{at}]: {reason}"));
        if !args.kinds.contains(&endpoint.kind()) {
            return Err(refused("its kind is not in `kinds`."));
        }
        let target = Target::read(endpoint).map_err(refused)?;
        if !targets.iter().any(|known| known.is_same(&target)) {
            kept.push(endpoint);
            targets.push(target);
        }
    }
    Ok((kept, targets))
}

#[derive(Default)]
struct Report {
    matched: Vec<Value>,
    not_found: Vec<Value>,
    ambiguous: Vec<Value>,
    not_checked: Vec<Value>,
}

fn unscanned_warnings(args: &CompareEndpointsArgs) -> Vec<String> {
    let is_empty = |kind: &&RequestKind| !args.endpoints.iter().any(|e| e.kind() == **kind);
    let warning = |kind| {
        format!("No endpoint of kind {} was sent, so all its requests count as not found. Check that the scan was complete.", json!(kind))
    };
    args.kinds.iter().filter(is_empty).map(warning).collect()
}

const ADD_ONLY_NOTE: &str = "This collection is add-only: create the new endpoints only. \
    Matched requests cannot be updated and nothing can be listed for removal. The user can \
    turn add-only off in Papan.";

pub fn compare_endpoints(app_data: &Path, args: CompareEndpointsArgs) -> Result<Value, AppError> {
    let (endpoints, targets) = targets(&args)?;
    let mut store = Store::open_existing(app_data)?;
    let tree = store.read_tree(&args.collection_id)?;
    let mut nodes = Vec::new();
    leaves(&tree.children, &mut nodes);

    let mut report = Report::default();
    let mut requests = Vec::new();
    for node in nodes {
        let found = match node.request_kind {
            Some(kind) if !args.kinds.contains(&kind) => Err(NOT_SCANNED),
            _ => read(&mut store, &args.collection_id, node),
        };
        match found {
            Ok(saved) => requests.push(saved),
            Err(reason) => report.skip(&node.path, reason),
        }
    }
    let covered = report.compare(&requests, &endpoints, &targets);
    let new: Vec<Value> = endpoints
        .iter()
        .zip(covered)
        .filter(|(_, covered)| !covered)
        .map(|(endpoint, _)| endpoint.shown())
        .collect();
    let mut result = json!({
        "matched": report.matched,
        "new": new,
        "not_found": report.not_found,
        "ambiguous": report.ambiguous,
        "not_checked": report.not_checked,
        "warnings": unscanned_warnings(&args),
    });
    let add_only = store.is_add_only(&args.collection_id);
    result["add_only"] = json!(add_only);
    if add_only {
        result["note"] = json!(ADD_ONLY_NOTE);
    } else if !report.not_found.is_empty() {
        result["note"] = json!(REMOVAL_NOTE);
    }
    Ok(result)
}

impl Report {
    fn skip(&mut self, path: &str, reason: &str) {
        let entry = json!({ "path": path, "reason": reason });
        self.not_checked.push(entry);
    }

    /// Sorts the requests; returns for each endpoint whether a request is or could be it.
    fn compare(
        &mut self,
        requests: &[Saved],
        endpoints: &[&Endpoint],
        targets: &[Target],
    ) -> Vec<bool> {
        let mut taken = Taken::new();
        for saved in requests {
            saved.call.take(targets, &mut taken);
        }
        let mut covered = vec![false; targets.len()];
        let mut callers: Vec<Vec<Value>> = vec![Vec::new(); targets.len()];
        for saved in requests {
            match saved.call.fit(targets, &taken, &saved.content) {
                Fit::Exact(found) => {
                    for at in found {
                        callers[at].push(saved.shown());
                    }
                }
                Fit::Possible(reason, found) => {
                    let shown: Vec<Value> = found.iter().map(|at| endpoints[*at].shown()).collect();
                    self.ambiguous.push(json!({
                        "reason": reason, "requests": [saved.shown()], "endpoints": shown
                    }));
                    for at in found {
                        covered[at] = true;
                    }
                }
                Fit::None => self.not_found.push(saved.shown()),
                Fit::Unknown(reason) => self.skip(&saved.path, reason),
            }
        }
        for (at, requests) in callers.into_iter().enumerate() {
            covered[at] |= !requests.is_empty();
            let endpoint = endpoints[at].shown();
            match requests.as_slice() {
                [] => {}
                [request] => self
                    .matched
                    .push(json!({ "endpoint": endpoint, "request": request })),
                _ => self.ambiguous.push(json!({
                    "reason": SEVERAL_REQUESTS, "requests": requests, "endpoints": [endpoint]
                })),
            }
        }
        covered
    }
}

#[cfg(test)]
#[path = "rescan_tests.rs"]
mod tests;
