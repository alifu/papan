//! The MCP tools. Each one is a thin wrapper over a function in `read` or `write`.

use std::path::PathBuf;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{schemars, tool, tool_handler, tool_router, ServerHandler, ServiceExt};
use serde::Deserialize;
use serde_json::Value;

use super::read;
use super::removal::{self, MarkForRemovalArgs};
use super::rescan::{self, CompareEndpointsArgs};
use super::write::{
    self, CreateCollectionArgs, CreateFolderArgs, CreateRequestArgs, UpdateCollectionArgs,
    UpdateFolderArgs, UpdateRequestArgs,
};
use super::write_env::{self, CreateEnvironmentArgs, SetVariablesArgs, UpdateEnvironmentArgs};
use super::write_protos::{self, WriteProtosArgs};
use super::write_scripts::{self, GetScriptsArgs};
use crate::error::AppError;

/// Must match `identifier` in `tauri.conf.json`; a test checks it.
const APP_IDENTIFIER: &str = "com.papan-lifux.app";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CollectionArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct RequestArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// A request node's `path` from `list_collections`.
    path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EnvironmentArgs {
    /// `collection.id` from `list_collections`.
    collection_id: String,
    /// An environment's `env` from `list_environments`.
    env: String,
}

#[derive(Debug, Clone)]
struct PapanServer {
    app_data: PathBuf,
}

/// A failed lookup is a tool error the assistant can read, not a protocol error.
fn reply(result: Result<Value, AppError>) -> CallToolResult {
    match result {
        Ok(value) => CallToolResult::success(vec![ContentBlock::text(value.to_string())]),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
    }
}

#[tool_router]
impl PapanServer {
    #[tool(
        description = "List the collections open in Papan, with their folders and requests. A collection with add_only true takes only new folders, requests, environments, variables and .proto files: every change to an existing item is refused."
    )]
    fn list_collections(&self) -> CallToolResult {
        reply(read::list_collections(&self.app_data))
    }

    #[tool(
        description = "Read one request and its revision. Secret values are returned as <hidden>."
    )]
    fn get_request(&self, Parameters(args): Parameters<RequestArgs>) -> CallToolResult {
        reply(read::get_request(
            &self.app_data,
            &args.collection_id,
            &args.path,
        ))
    }

    #[tool(description = "List a collection's environments and its collection variables.")]
    fn list_environments(&self, Parameters(args): Parameters<CollectionArgs>) -> CallToolResult {
        reply(read::list_environments(&self.app_data, &args.collection_id))
    }

    #[tool(
        description = "Read one environment. Secret variables have no value; other secrets are <hidden>."
    )]
    fn get_environment(&self, Parameters(args): Parameters<EnvironmentArgs>) -> CallToolResult {
        reply(read::get_environment(
            &self.app_data,
            &args.collection_id,
            &args.env,
        ))
    }

    #[tool(
        description = "Compare the endpoints you found in the code with a collection's requests. Read-only: it changes and deletes nothing. Scan the whole code first: a request of a kind in kinds that fits no endpoint you send is reported in not_found. matched: the request to update. new: endpoints without a request; check not_checked before you create one. ambiguous: several could fit, so do not guess: read the code again or ask the user. not_checked: could not be compared, which does not mean removed. Show the full not_found list to the user as removal candidates, with name, path and call. Do not delete any of them, in Papan or on disk; mark the ones the user approved with mark_for_removal; ambiguous and not_checked requests are never removal candidates. If many differ only by a leading path, the base URL variable holds that part: send the paths without it and compare again. When add_only is true, only create the new ones: do not update matched requests or mark anything for removal."
    )]
    fn compare_endpoints(
        &self,
        Parameters(args): Parameters<CompareEndpointsArgs>,
    ) -> CallToolResult {
        reply(rescan::compare_endpoints(&self.app_data, args))
    }

    #[tool(
        description = "Ask the user to remove requests, folders, environments or a whole collection. Deletes nothing: the items are added to Pending removals in Papan, where the user selects what goes to the system Trash. You cannot take an item off that list or confirm it. Mark only what the user agreed to remove, and mark a whole collection only when they asked for that. Refused in an add-only collection."
    )]
    fn mark_for_removal(&self, Parameters(args): Parameters<MarkForRemovalArgs>) -> CallToolResult {
        reply(removal::mark_for_removal(&self.app_data, args))
    }

    #[tool(
        description = "Create a collection in a new folder inside parent_folder, usually the API project's root. Tell the user where it was made."
    )]
    fn create_collection(
        &self,
        Parameters(args): Parameters<CreateCollectionArgs>,
    ) -> CallToolResult {
        reply(write::create_collection(&self.app_data, args))
    }

    #[tool(
        description = "Rename a collection or change its scripts. Its folder stays where it is. Scripts need the revision from get_scripts; an unsent phase is kept. New or changed scripts do not run until the user approves them in Papan. Refused in an add-only collection."
    )]
    fn update_collection(
        &self,
        Parameters(args): Parameters<UpdateCollectionArgs>,
    ) -> CallToolResult {
        reply(write::update_collection(&self.app_data, args))
    }

    #[tool(
        description = "Create a folder in a collection, optionally with its scripts, which do not run until the user approves them in Papan."
    )]
    fn create_folder(&self, Parameters(args): Parameters<CreateFolderArgs>) -> CallToolResult {
        reply(write::create_folder(&self.app_data, args))
    }

    #[tool(
        description = "Rename a folder or change its scripts. Its path stays the same. Scripts need the revision from get_scripts; an unsent phase is kept. New or changed scripts do not run until the user approves them in Papan. Refused in an add-only collection."
    )]
    fn update_folder(&self, Parameters(args): Parameters<UpdateFolderArgs>) -> CallToolResult {
        reply(write::update_folder(&self.app_data, args))
    }

    #[tool(
        description = "Create an http, graphql, soap, ws (WebSocket) or grpc request. graphql: body type graphql and an optional subscription {url, init_payload}. soap: body type xml and soap {version, action, wsdl}. ws: ws {subprotocols, messages}, no body or scripts. grpc: method POST, url http(s)://host:port without a path, metadata in headers, and grpc {source, protos, import_paths, service, method, message, deadline_ms}, no body or scripts; source protos needs files from write_protos, reflection needs none; message is JSON; a literal -bin metadata value is refused as a secret. A section of another kind is refused. Put credentials in {{variables}}: literal secrets are refused. File paths in binary and multipart bodies are refused: ask the user to pick the file in Papan. Its scripts do not run until the user approves them in Papan. Nothing that can carry a secret is sent to the address until the user approves its host in Papan."
    )]
    fn create_request(&self, Parameters(args): Parameters<CreateRequestArgs>) -> CallToolResult {
        reply(write::create_request(&self.app_data, args))
    }

    #[tool(
        description = "Update an http, graphql, soap, ws or grpc request; its kind cannot change. Unsent fields are kept, sent lists replace the list (an unsent key of a row, part or message is kept when its name is unique), and <hidden> keeps the value on disk. A hidden value cannot be replaced or removed, not even by a {{variable}}: the user changes it in Papan. The file path of a binary body or a part can be kept but not set or changed: the user picks files in Papan. New or changed scripts do not run until the user approves them in Papan. While a grpc message holds a hidden value, its source, protos and import_paths cannot change. A changed address, or a disabled verify_tls, gets no secret until the user approves its host in Papan. Needs the revision from get_request. Refused in an add-only collection."
    )]
    fn update_request(&self, Parameters(args): Parameters<UpdateRequestArgs>) -> CallToolResult {
        reply(write::update_request(&self.app_data, args))
    }

    #[tool(
        description = "Write .proto files into the collection's protos folder, for grpc requests: at most 200 files of 5 MiB, each with a relative path such as greeter/v1/greeter.proto. Papan compiles only files up to 1 MiB. Send the imported files too; google/protobuf files are built in. All files are checked before any is written. A file with other content is only overwritten with replace: true, and never in an add-only collection, where files that change what a saved request compiles to are refused too. A change of the definitions that a saved request uses is reported in warnings, and refused while its message holds a hidden value."
    )]
    fn write_protos(&self, Parameters(args): Parameters<WriteProtosArgs>) -> CallToolResult {
        reply(write_protos::write_protos(&self.app_data, args))
    }

    #[tool(
        description = "Read the pre-request and post-response scripts of a collection or folder, and their revision. A script that could hold a secret is returned as <hidden>."
    )]
    fn get_scripts(&self, Parameters(args): Parameters<GetScriptsArgs>) -> CallToolResult {
        reply(write_scripts::get_scripts(&self.app_data, args))
    }

    #[tool(
        description = "Create an environment, optionally with variables, as in set_variables. An address in them gets no secret until the user approves its host in Papan."
    )]
    fn create_environment(
        &self,
        Parameters(args): Parameters<CreateEnvironmentArgs>,
    ) -> CallToolResult {
        reply(write_env::create_environment(&self.app_data, args))
    }

    #[tool(
        description = "Rename an environment. Its `env` stays the same. Refused in an add-only collection."
    )]
    fn update_environment(
        &self,
        Parameters(args): Parameters<UpdateEnvironmentArgs>,
    ) -> CallToolResult {
        reply(write_env::update_environment(&self.app_data, args))
    }

    #[tool(
        description = "Add or update variables by name in an environment, or in the collection when env is absent; other variables stay. In an add-only collection only names that no overlapping scope has can be added. A secret gets no value: the user fills it in Papan. The value set is the shared initial value, and a user's local current value still wins. A changed address gets no secret until the user approves its host in Papan. A change is refused when it would send a hidden value to another host, or when a script holding a hidden value names the variable. Files that could not be read, and so were not checked, are named in warnings."
    )]
    fn set_variables(&self, Parameters(args): Parameters<SetVariablesArgs>) -> CallToolResult {
        reply(write_env::set_variables(&self.app_data, args))
    }
}

#[tool_handler]
impl ServerHandler for PapanServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("papan", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Read, create and update the API collections, folders, HTTP, GraphQL, SOAP, WebSocket and gRPC requests, .proto files, scripts, \
                 environments and variables in Papan. Nothing can be moved, deleted, sent, \
                 trusted or approved; mark_for_removal only lists items for the user to remove in Papan. Scripts you write or change stay off until the user \
                 approves them in Papan: tell the user which ones. A host you set or change gets no \
                 secret until the user approves it when sending: tell the user that too. Secret values show as <hidden>: send it back to keep the value. For \
                 new credentials use {{variables}}, and make them secret variables for the user \
                 to fill in. After a new scan of the code use compare_endpoints, and show the user what \
                 it did not find: never delete those requests without their approval, and mark the approved ones with mark_for_removal. A collection with add_only true is only added to: never update or remove what it has; only the user can turn that off, in Papan. On a conflict, read again and repeat the change.",
            )
    }
}

/// The folder Tauri's `app_data_dir` resolves to; `PAPAN_APP_DATA` overrides it.
fn app_data_dir() -> Result<PathBuf, AppError> {
    std::env::var_os("PAPAN_APP_DATA")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|dir| dir.join(APP_IDENTIFIER)))
        .ok_or_else(|| AppError::internal("Could not locate the app data directory."))
}

fn failed(detail: impl ToString) -> AppError {
    AppError::internal("The MCP server stopped with an error.").with_detail(detail.to_string())
}

/// Serves MCP on stdin/stdout until the client disconnects. Stdout carries the protocol,
/// so nothing else may print to it.
pub fn run_stdio() -> Result<(), AppError> {
    let server = PapanServer {
        app_data: app_data_dir()?,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(failed)?;
    runtime.block_on(async {
        let service = server
            .serve(rmcp::transport::stdio())
            .await
            .map_err(failed)?;
        service.waiting().await.map_err(failed)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_identifier_of_the_app() {
        let config: Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();

        assert_eq!(config["identifier"], APP_IDENTIFIER);
    }
}
