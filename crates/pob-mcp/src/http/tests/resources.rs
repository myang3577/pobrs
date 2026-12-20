//! The build resources over HTTP: the list, a read, and the notifications of a change for a
//! client with a connection (`resources/subscribe`) and for a client of 2026-07-28
//! (`subscriptions/listen`).

use std::net::TcpListener;

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::{BuildSession, ChangeSource, SessionKind, Sessions};
use serde_json::json;

use super::super::{McpEndpoint, start_on};
use super::client::{EventStream, TestResult, connection_headers, initialize, post, request};

const W1_BUILD: &str = "pobrs://session/w1/build.xml";

/// An endpoint over sessions with the window `w1`.
struct TestServer {
    _fixture: DesktopFixture,
    sessions: Sessions,
    window: BuildSession,
    endpoint: McpEndpoint,
}

impl TestServer {
    fn start(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let fixture = DesktopFixture::new(name)?;
        let root = fixture.root();
        let sessions = Sessions::new(root, pob_session::assets::AssetStore::default());
        let (_, window) = sessions.open(SessionKind::Window, Game::Poe1);
        let endpoint = start_on(TcpListener::bind("127.0.0.1:0")?, sessions.clone())?;
        Ok(Self {
            _fixture: fixture,
            sessions,
            window,
            endpoint,
        })
    }

    /// Edits the build of `w1` as the user does in its window, and expects the update of its
    /// resource as the next message of `events`.
    fn expect_window_update(&self, events: &mut EventStream) -> TestResult {
        self.window
            .set_build_header(Some(42), "Marauder", None, None)?;
        self.window.notify_change(ChangeSource::User);
        let updated = events.next_message()?;
        assert_eq!(
            (&updated["method"], &updated["params"]["uri"]),
            (&json!("notifications/resources/updated"), &json!(W1_BUILD))
        );
        Ok(())
    }
}

#[test]
fn a_subscribed_client_with_a_connection_gets_each_change() -> TestResult {
    let test = TestServer::start("mcp_resources_subscribe")?;
    let address = test.endpoint.address();
    let (session, server) = initialize(address)?;
    let capabilities = &server["result"]["capabilities"]["resources"];
    assert_eq!(
        (&capabilities["subscribe"], &capabilities["listChanged"]),
        (&json!(true), &json!(true))
    );
    let headers = connection_headers(&session);

    let list = post(address, &headers, &request(2, "resources/list", &json!({})))?.message()?;
    assert_eq!(list["result"]["resources"][0]["uri"], W1_BUILD, "{list}");
    let read = post(
        address,
        &headers,
        &request(3, "resources/read", &json!({"uri": W1_BUILD})),
    )?
    .message()?;
    let xml = read["result"]["contents"][0]["text"]
        .as_str()
        .ok_or_else(|| format!("no build XML in {read}"))?;
    assert!(xml.contains("<PathOfBuilding"), "{xml}");
    let unknown = post(
        address,
        &headers,
        &request(
            4,
            "resources/subscribe",
            &json!({"uri": "file:///build.xml"}),
        ),
    )?
    .message()?;
    assert!(unknown.get("error").is_some(), "{unknown}");
    let subscribed = post(
        address,
        &headers,
        &request(5, "resources/subscribe", &json!({"uri": W1_BUILD})),
    )?
    .message()?;
    assert!(subscribed.get("result").is_some(), "{subscribed}");

    let mut events = EventStream::open(address, "GET", &headers, None)?;
    let _ = test.sessions.open(SessionKind::Windowless, Game::Poe1);
    assert_eq!(
        events.next_method()?,
        "notifications/resources/list_changed"
    );
    test.expect_window_update(&mut events)?;

    test.endpoint.stop();
    Ok(())
}

#[test]
fn a_listening_client_of_2026_07_28_gets_each_change() -> TestResult {
    const VERSION: &str = "2026-07-28";
    let test = TestServer::start("mcp_resources_listen")?;
    let listen = request(
        1,
        "subscriptions/listen",
        &json!({
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": VERSION,
                "io.modelcontextprotocol/clientCapabilities": {},
            },
            "notifications": {
                "resourcesListChanged": true,
                "resourceSubscriptions": [W1_BUILD, "file:///build.xml"],
            },
        }),
    );
    let headers = [
        ("MCP-Protocol-Version", VERSION),
        ("Mcp-Method", "subscriptions/listen"),
    ];
    let mut events = EventStream::open(test.endpoint.address(), "POST", &headers, Some(&listen))?;
    let acknowledged = events.next_message()?;
    assert_eq!(
        acknowledged["method"], "notifications/subscriptions/acknowledged",
        "{acknowledged}"
    );
    assert_eq!(
        acknowledged["params"]["notifications"],
        json!({"resourcesListChanged": true, "resourceSubscriptions": [W1_BUILD]})
    );

    test.expect_window_update(&mut events)?;
    let _ = test.sessions.open(SessionKind::Windowless, Game::Poe1);
    assert_eq!(
        events.next_method()?,
        "notifications/resources/list_changed"
    );

    test.endpoint.stop();
    Ok(())
}
