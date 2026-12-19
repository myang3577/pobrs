//! A small HTTP client of the endpoint: requests, whole responses, and server-sent event streams.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};

use super::super::PATH;

pub(super) type TestResult = Result<()>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The protocol version of a client with a connection: the last version with sessions over HTTP.
pub(super) const CONNECTION_VERSION: &str = "2025-06-18";

/// An HTTP response.
pub(super) struct Response {
    pub(super) status: u16,
    headers: Vec<(String, String)>,
    pub(super) body: String,
}

impl Response {
    pub(super) fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }

    /// The JSON-RPC message of the body, which is JSON or a stream of server-sent events.
    pub(super) fn message(&self) -> Result<Value> {
        if self.body.trim_start().starts_with('{') {
            return Ok(serde_json::from_str(&self.body)?);
        }
        self.body
            .lines()
            .find_map(sse_message)
            .ok_or_else(|| format!("no message in {:?}", self.body).into())
    }
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// The JSON-RPC message of the server-sent event line `line`.
fn sse_message(line: &str) -> Option<Value> {
    let data = line.trim_end().strip_prefix("data:")?;
    serde_json::from_str::<Value>(data.trim())
        .ok()
        .filter(|message| message.get("jsonrpc").is_some())
}

pub(super) fn request(id: u32, method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// The status line, the headers, and the reader of the body of a response.
struct Head {
    status: u16,
    headers: Vec<(String, String)>,
    reader: BufReader<TcpStream>,
}

/// Sends a request with `method` and the extra headers `headers` to the endpoint at `address`,
/// with `body` when it is a POST, and reads the status line and the headers of the response.
fn send(
    address: SocketAddr,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<&Value>,
) -> Result<Head> {
    let body = body.map_or_default(Value::to_string);
    let mut request = format!(
        "{method} {PATH} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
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
    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader.read_line(&mut status_line)?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .ok_or("no status")?
        .parse()?;
    let mut response_headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').ok_or("bad header")?;
        response_headers.push((name.to_owned(), value.trim().to_owned()));
    }
    Ok(Head {
        status,
        headers: response_headers,
        reader,
    })
}

/// Sends a POST of `body` with the extra headers `headers` and reads the whole response.
pub(super) fn post(
    address: SocketAddr,
    headers: &[(&str, &str)],
    body: &Value,
) -> Result<Response> {
    let Head {
        status,
        headers,
        mut reader,
    } = send(address, "POST", headers, Some(body))?;
    let body = if is_chunked(&headers) {
        let mut body = String::new();
        while let Some(chunk) = read_chunk(&mut reader)? {
            body.push_str(&chunk);
        }
        body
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

fn is_chunked(headers: &[(String, String)]) -> bool {
    header(headers, "transfer-encoding").is_some_and(|value| value.eq_ignore_ascii_case("chunked"))
}

/// Reads the next chunk of a chunked body. `None` at the end of the body.
fn read_chunk(reader: &mut BufReader<TcpStream>) -> Result<Option<String>> {
    let mut size = String::new();
    reader.read_line(&mut size)?;
    let size = usize::from_str_radix(size.trim(), 16)?;
    if size == 0 {
        return Ok(None);
    }
    let mut chunk = vec![0; size + 2];
    reader.read_exact(&mut chunk)?;
    chunk.truncate(size);
    Ok(Some(String::from_utf8(chunk)?))
}

/// The server-sent events of an open response.
pub(super) struct EventStream {
    reader: BufReader<TcpStream>,
    pending: String,
}

impl EventStream {
    /// Sends a request with `method` and reads the head of its event stream.
    pub(super) fn open(
        address: SocketAddr,
        method: &str,
        headers: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Result<Self> {
        let Head {
            status,
            headers,
            reader,
        } = send(address, method, headers, body)?;
        if status != 200 || !is_chunked(&headers) {
            return Err(format!("no event stream: status {status}, headers {headers:?}").into());
        }
        Ok(Self {
            reader,
            pending: String::new(),
        })
    }

    /// The next JSON-RPC message of the stream.
    pub(super) fn next_message(&mut self) -> Result<Value> {
        loop {
            if let Some(end) = self.pending.find('\n') {
                let line: String = self.pending.drain(..=end).collect();
                if let Some(message) = sse_message(&line) {
                    return Ok(message);
                }
                continue;
            }
            let chunk = read_chunk(&mut self.reader)?.ok_or("the event stream ended")?;
            self.pending.push_str(&chunk);
        }
    }

    /// The method of the next JSON-RPC message of the stream.
    pub(super) fn next_method(&mut self) -> Result<String> {
        let message = self.next_message()?;
        message["method"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("no method in {message}").into())
    }
}

/// Runs the handshake of a client with a connection and returns its session header and the
/// answer of the server to `initialize`.
pub(super) fn initialize(address: SocketAddr) -> Result<(String, Value)> {
    let initialize = post(
        address,
        &[],
        &request(
            1,
            "initialize",
            &json!({"protocolVersion": CONNECTION_VERSION, "capabilities": {},
                "clientInfo": {"name": "test", "version": "1"}}),
        ),
    )?;
    if initialize.status != 200 {
        return Err(format!("initialize failed: {}", initialize.body).into());
    }
    let server = initialize.message()?;
    let session = initialize
        .header("mcp-session-id")
        .ok_or("no session header")?
        .to_owned();
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let headers = connection_headers(&session);
    let status = post(address, &headers, &initialized)?.status;
    if status != 202 {
        return Err(format!("notifications/initialized got {status}").into());
    }
    Ok((session, server))
}

/// The headers of each later request of the connection with the session header `session`.
pub(super) fn connection_headers(session: &str) -> [(&'static str, &str); 2] {
    [
        ("Mcp-Session-Id", session),
        ("MCP-Protocol-Version", CONNECTION_VERSION),
    ]
}
