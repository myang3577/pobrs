//! The MCP server handler: the protocol side of the tools.

use std::sync::Arc;

use pob_session::Sessions;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{Json, ServerHandler, tool, tool_handler, tool_router};

use crate::tools::{
    Breakdown, BreakdownParams, BuildConfig, BuildItems, ClosedSession, ExportedBuild,
    OpenSessionParams, PassiveTree, SearchParams, SearchResults, SessionInfo, SessionList,
    SessionParams, SessionRead, Skills, Stats, StatsParams, Summary, ToolResult, Tools,
};

/// What the agent learns about the server at the start of a connection.
const INSTRUCTIONS: &str = "pobrs is a Path of Building app for Path of Exile 1 and 2. Each \
    open build is a session: `w1`, `w2`, ... are the windows of the user, and `s1`, `s2`, ... are \
    sessions without a window that `open_session` opens. Call `list_sessions` first. The tools \
    read builds and do not change what the user sees. Each read returns the `generation` and \
    `revision` of the build that it read.";

/// The tool answer of the protocol: the JSON answer, or the error message as a tool error.
type Answer<T> = Result<Json<T>, String>;

/// The MCP server of one connection.
#[derive(Debug, Clone)]
pub(crate) struct PobMcp {
    tools: Arc<Tools>,
    tool_router: ToolRouter<Self>,
}

impl PobMcp {
    /// Creates the server over `sessions`.
    pub(crate) fn new(sessions: Sessions) -> Self {
        Self {
            tools: Arc::new(Tools::new(sessions)),
            tool_router: Self::tool_router(),
        }
    }

    /// Runs `tool` on a blocking thread, because a tool waits for session locks and calculates.
    async fn run<T: Send + 'static>(
        &self,
        tool: impl FnOnce(&Tools) -> ToolResult<T> + Send + 'static,
    ) -> Answer<T> {
        let tools = Arc::clone(&self.tools);
        tokio::task::spawn_blocking(move || tool(&tools))
            .await
            .map_err(|error| format!("the tool failed: {error}"))?
            .map(Json)
            .map_err(|error| error.to_string())
    }
}

#[tool_router]
impl PobMcp {
    #[tool(
        description = "List the open sessions: the windows of pobrs and the sessions \
        without a window. Each entry has the session ID, whether it has a window and is the \
        last active window of pobrs, the game, the saved build name, the class, the ascendancy, \
        the level, whether it has unsaved changes, and its generation and revision."
    )]
    async fn list_sessions(&self) -> Answer<SessionList> {
        self.run(|tools| Ok(tools.list_sessions())).await
    }

    #[tool(description = "Open a session without a window. `from` is one of \
        `{\"code\": share code}`, `{\"xml\": build XML}`, `{\"saved_build\": path of a saved \
        build}`, or `{\"new\": \"poe1\" | \"poe2\"}`. pobrs does not download links. Returns the \
        new session.")]
    async fn open_session(
        &self,
        Parameters(params): Parameters<OpenSessionParams>,
    ) -> Answer<SessionInfo> {
        self.run(move |tools| tools.open_session(&params.from))
            .await
    }

    #[tool(
        description = "Close a session without a window. A window session is an error: only \
        the user closes a window."
    )]
    async fn close_session(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<ClosedSession> {
        self.run(move |tools| tools.close_session(&params.session))
            .await
    }

    #[tool(
        description = "The summary of a build: game, class, ascendancy, level, passive \
        points, main skill, the stats of the sidebar of pobrs, and warnings. The `breakdown` of \
        a stat is the argument of `get_breakdown`."
    )]
    async fn get_summary(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<Summary>> {
        self.run(move |tools| tools.get_summary(&params.session))
            .await
    }

    #[tool(
        description = "The calculated stats of a build by name, such as `Life` or \
        `TotalDPS`. `filter` keeps the stats whose name contains it, ignoring case."
    )]
    async fn get_stats(
        &self,
        Parameters(params): Parameters<StatsParams>,
    ) -> Answer<SessionRead<Stats>> {
        self.run(move |tools| tools.get_stats(&params.session, params.filter.as_deref()))
            .await
    }

    #[tool(
        description = "How pobrs calculated a stat: the lines of the calculation and the \
        modifiers that add to it, with their sources. `stat` is the `breakdown` of a stat of \
        `get_summary`, such as `Life`."
    )]
    async fn get_breakdown(
        &self,
        Parameters(params): Parameters<BreakdownParams>,
    ) -> Answer<SessionRead<Breakdown>> {
        self.run(move |tools| tools.get_breakdown(&params.session, &params.stat))
            .await
    }

    #[tool(
        description = "The active passive tree spec of a build: the tree specs, the tree \
        version, the points, the allocated nodes with their stats, and the jewel sockets."
    )]
    async fn get_tree(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<PassiveTree>> {
        self.run(move |tools| tools.get_tree(&params.session)).await
    }

    #[tool(
        description = "The items of a build: the item sets, the equipped slots of the \
        active item set, and each item with its text in the format of Path of Building."
    )]
    async fn get_items(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<BuildItems>> {
        self.run(move |tools| tools.get_items(&params.session))
            .await
    }

    #[tool(
        description = "The skills of a build: the skill sets, the main skill group, and \
        each skill group of the active skill set with its gems."
    )]
    async fn get_skills(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<Skills>> {
        self.run(move |tools| tools.get_skills(&params.session))
            .await
    }

    #[tool(
        description = "The configuration of a build: the config sets, the options of the \
        active config set, the numbers that empty options stand for, and the custom modifiers."
    )]
    async fn get_config(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<BuildConfig>> {
        self.run(move |tools| tools.get_config(&params.session))
            .await
    }

    #[tool(description = "Export a build as a Path of Building share code and as build XML.")]
    async fn export_build(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<ExportedBuild>> {
        self.run(move |tools| tools.export_build(&params.session))
            .await
    }

    #[tool(
        description = "Search the game data of the game of a session: `gem` (by name), \
        `unique` (by name or base), `base` (by name), `node` (passive nodes of the tree version \
        of the build, by name or stat), or `mod` (item modifiers, by affix name or line). \
        `query` matches ignoring case. `limit` is 20 by default, at most 100."
    )]
    async fn search_data(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Answer<SessionRead<SearchResults>> {
        self.run(move |tools| tools.search_data(&params)).await
    }
}

#[tool_handler(router = self.tool_router)]
#[expect(
    clippy::unused_async_trait_impl,
    reason = "the tool_handler macro writes async trait functions that do not await"
)]
impl ServerHandler for PobMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("pobrs", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}
