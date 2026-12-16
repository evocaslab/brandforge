//! `brandforge agent-help`: the plain-text page for AI agents (port of `agenthelp.py`).
//!
//! The page is `agent_help.txt`, the Python text with its one placeholder filled; `tests/cli.rs` compares the output
//! with the Python one (`tests/data/parity/agent-help.txt`).

const PAGE: &str = include_str!("agent_help.txt");

/// The page, with the JSON schema version filled in.
#[must_use]
pub fn page(json_schema_version: u32) -> String {
    PAGE.replace("{json_schema_version}", &json_schema_version.to_string())
}
