//! `papan mcp`: the store exposed to AI assistants over MCP (plans 14 and 14b).

mod add_only;
mod mask;
mod mask_detect;
mod mask_json;
mod mask_url;
mod merge;
mod merge_auth;
mod merge_body;
mod merge_sections;
mod patch;
mod read;
mod removal;
mod rescan;
mod rescan_graphql;
mod rescan_match;
mod rescan_path;
mod restore;
mod restore_url;
mod server;
mod var_guard;
mod write;
mod write_env;
mod write_protos;
mod write_scripts;

pub(crate) use mask::hides_variable;
pub(crate) use merge::holds_literal;
pub use server::run_stdio;
