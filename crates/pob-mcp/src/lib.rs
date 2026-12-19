//! The MCP endpoint of pobrs. Agents list, open, and read the build sessions of the app over
//! Streamable HTTP at `http://127.0.0.1:7627/mcp` while the app runs.

mod handler;
mod http;
mod tools;

pub use http::{ADDRESS, McpEndpoint, PATH, serve, start};
