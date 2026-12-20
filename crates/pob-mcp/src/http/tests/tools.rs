//! The endpoint over HTTP: the MCP handshake, the tool list, a tool call, and the `Origin` check.

use std::net::TcpListener;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{SessionKind, Sessions};
use serde_json::json;

use super::super::start_on;
use super::client::{TestResult, connection_headers, initialize, post, request};

#[test]
fn a_client_lists_and_calls_the_tools_and_a_browser_is_refused() -> TestResult {
    let fixture = DesktopFixture::new("mcp_http")?;
    let root = fixture.root();
    let sessions = Sessions::new(root, pob_session::assets::AssetStore::default());
    let (window, _) = sessions.open(SessionKind::Window, Game::Poe1);
    let endpoint = start_on(TcpListener::bind("127.0.0.1:0")?, sessions)?;
    let address = endpoint.address();

    let (session, server) = initialize(address)?;
    assert_eq!(server["result"]["serverInfo"]["name"], "pobrs");
    let headers = connection_headers(&session);

    let list = post(address, &headers, &request(2, "tools/list", &json!({})))?.message()?;
    let mut names: Vec<_> = list["result"]["tools"]
        .as_array()
        .ok_or("no tools")?
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "anoint_ranking",
            "apply_edits",
            "close_session",
            "compare",
            "evaluate_edits",
            "export_build",
            "gem_ranking",
            "get_breakdown",
            "get_config",
            "get_items",
            "get_skills",
            "get_stats",
            "get_summary",
            "get_tree",
            "import_build",
            "list_sessions",
            "node_power",
            "open_session",
            "redo",
            "save_build",
            "search_data",
            "undo",
        ]
    );

    let call = request(
        3,
        "tools/call",
        &json!({"name": "list_sessions", "arguments": {}}),
    );
    let answer = post(address, &headers, &call)?.message()?;
    let result = &answer["result"];
    assert_eq!(result["isError"], false, "{answer}");
    assert_eq!(
        result["structuredContent"]["sessions"][0]["session"],
        window.to_string()
    );

    let call = request(
        4,
        "tools/call",
        &json!({"name": "get_summary",
        "arguments": {"session": "w9"}}),
    );
    let answer = post(address, &headers, &call)?.message()?;
    assert_eq!(answer["result"]["isError"], true, "{answer}");

    let browser = post(
        address,
        &[("Origin", "https://example.com")],
        &request(5, "tools/list", &json!({})),
    )?;
    assert_eq!(browser.status, 403);

    endpoint.stop();
    Ok(())
}
