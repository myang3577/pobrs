//! The MCP endpoint of pobrs. Agents list, open, read, and edit the build sessions of the app
//! over Streamable HTTP at `http://127.0.0.1:7627/mcp` while the app runs, and watch the build
//! resources of the sessions for changes.

mod handler;
mod http;
mod notifications;
mod resources;
mod tools;

pub use http::{ADDRESS, McpEndpoint, PATH, serve, start};
