//! The endpoint over HTTP: the MCP handshake, the tool list, a tool call, and the `Origin` check.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{SessionKind, Sessions};
use serde_json::{Value, json};

use super::{PATH, start_on};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The protocol version of the client: a version with sessions over HTTP.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// An HTTP response.
struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The JSON-RPC message of the body, which is JSON or a stream of server-sent events.
    fn message(&self) -> Result<Value, Box<dyn std::error::Error>> {
        if self.body.trim_start().starts_with('{') {
            return Ok(serde_json::from_str(&self.body)?);
        }
        self.body
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .filter_map(|data| serde_json::from_str::<Value>(data.trim()).ok())
            .find(|message| message.get("jsonrpc").is_some())
            .ok_or_else(|| format!("no message in {:?}", self.body).into())
    }
}

/// Sends a POST of `body` to the endpoint at `address` with the extra headers `headers`.
fn post(
    address: SocketAddr,
    headers: &[(&str, &str)],
    body: &Value,
) -> Result<Response, Box<dyn std::error::Error>> {
    let body = body.to_string();
    let mut request = format!(
        "POST {PATH} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\nConnection: close\r\n\
         Content-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        write!(request, "{name}: {value}\r\n")?;
    }
    request.push_str("\r\n");
    request.push_str(&body);

    let mut stream = TcpStream::connect(address)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.write_all(request.as_bytes())?;
    read_response(BufReader::new(stream))
}

fn read_response(mut reader: BufReader<TcpStream>) -> Result<Response, Box<dyn std::error::Error>> {
    let mut status_line = String::new();
    reader.read_line(&mut status_line)?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .ok_or("no status")?
        .parse()?;
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').ok_or("bad header")?;
        headers.push((name.to_owned(), value.trim().to_owned()));
    }
    let chunked = headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("transfer-encoding") && value.eq_ignore_ascii_case("chunked")
    });
    let body = if chunked {
        read_chunks(&mut reader)?
    } else {
        let mut body = String::new();
        reader.read_to_string(&mut body)?;
        body
    };
    Ok(Response {
        status,
        headers,
        body,
    })
}

fn read_chunks(reader: &mut BufReader<TcpStream>) -> Result<String, Box<dyn std::error::Error>> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.read_line(&mut size)?;
        let size = usize::from_str_radix(size.trim(), 16)?;
        if size == 0 {
            return Ok(String::from_utf8(body)?);
        }
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk)?;
        body.extend_from_slice(&chunk[..size]);
    }
}

fn request(id: u32, method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

#[test]
fn a_client_lists_and_calls_the_tools_and_a_browser_is_refused() -> TestResult {
    let fixture = DesktopFixture::new("mcp_http")?;
    let root = fixture.root();
    let sessions = Sessions::new(root.join("builds"), root.join("settings.json"));
    let (window, _) = sessions.open(SessionKind::Window, Game::Poe1);
    let endpoint = start_on(TcpListener::bind("127.0.0.1:0")?, sessions)?;
    let address = endpoint.address();

    let initialize = post(
        address,
        &[],
        &request(
            1,
            "initialize",
            &json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                "clientInfo": {"name": "test", "version": "1"}}),
        ),
    )?;
    assert_eq!(initialize.status, 200, "{}", initialize.body);
    let server = initialize.message()?;
    assert_eq!(server["result"]["serverInfo"]["name"], "pobrs");
    let session = initialize
        .header("mcp-session-id")
        .ok_or("no session header")?
        .to_owned();
    let headers = [
        ("Mcp-Session-Id", session.as_str()),
        ("MCP-Protocol-Version", PROTOCOL_VERSION),
    ];
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert_eq!(post(address, &headers, &initialized)?.status, 202);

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
