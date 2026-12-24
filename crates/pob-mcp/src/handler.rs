//! The MCP server handler: the protocol side of the tools.

use std::sync::Arc;

use async_channel::Receiver;
use pob_session::{SessionChange, Sessions};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    Implementation, ListResourcesResult, PaginatedRequestParams, ReadResourceRequestParams,
    ReadResourceResponse, ServerCapabilities, ServerConfig, SubscribeRequestParams,
    SubscriptionFilter, UnsubscribeRequestParams,
};
use rmcp::service::{NotificationContext, RequestContext, RoleServer, SubscriptionContext};
use rmcp::{ErrorData as McpError, Json, ServerHandler, tool, tool_handler, tool_router};

use crate::notifications::{self, Subscribed};
use crate::resources;

use crate::tools::{
    AnointRanking, AnointRankingParams, ApplyEditsParams, Breakdown, BreakdownParams, BuildConfig,
    BuildItems, ClosedSession, CompareParams, Comparison, EvaluateEditsParams, ExportedBuild,
    GemRanking, GemRankingParams, History, ImportBuildParams, NodePower, NodePowerParams,
    NumberFormat, OpenSessionParams, PassiveTree, SaveBuildParams, SearchParams, SearchResults,
    SessionInfo, SessionList, SessionParams, SessionRead, Skills, StatChanges, Stats, StatsParams,
    Summary, ToolResult, Tools,
};

/// What the agent learns about the server at the start of a connection.
const INSTRUCTIONS: &str = "pobrs is a Path of Building desktop app for Path of Exile 1 and 2. \
    Each open build is a session: `w1`, `w2`, ... are open app windows, and `s1`, `s2`, ... are \
    headless sessions created with `open_session`. Call `list_sessions` first. Every read returns \
    the build's `generation` and `revision`. `evaluate_edits` previews stat changes without \
    modifying the build. `apply_edits` applies changes and requires the `generation` and \
    `revision` from your last read so it won't overwrite user edits. Windowed builds update \
    immediately in the UI. `node_power`, `gem_ranking`, and `anoint_ranking` run many \
    calculations and may take a few seconds; they restart if the build changes mid-run. \
    `compare` lists stat differences between two builds. The resource \
    `pobrs://session/<id>/build.xml` exposes a session's build XML; subscribe to it to receive \
    notifications whenever the build changes (including user edits).";

/// The tool answer of the protocol: the JSON answer, or the error message as a tool error.
type Answer<T> = Result<Json<T>, String>;

/// The MCP server of one connection, or of one request of a client without a connection.
#[derive(Debug, Clone)]
pub(crate) struct PobMcp {
    sessions: Sessions,
    tools: Arc<Tools>,
    tool_router: ToolRouter<Self>,
    /// The changes of the sessions from the creation of the server, so that a subscription
    /// misses no change after the client subscribed.
    changes: Receiver<SessionChange>,
    subscribed: Subscribed,
}

impl PobMcp {
    /// Creates the server over `sessions`, whose number text uses `number_format`.
    pub(crate) fn new(sessions: Sessions, number_format: NumberFormat) -> Self {
        Self {
            changes: sessions.changes(),
            tools: Arc::new(Tools::new(sessions.clone(), number_format)),
            sessions,
            tool_router: Self::tool_router() + Self::edit_router() + Self::analysis_router(),
            subscribed: Subscribed::default(),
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
        description = "List all open sessions (both pobrs windows and headless sessions). Each \
        entry includes the session ID, whether it has a window and was last active, the game, \
        saved build name, class, ascendancy, level, unsaved status, generation, and revision."
    )]
    async fn list_sessions(&self) -> Answer<SessionList> {
        self.run(|tools| Ok(tools.list_sessions())).await
    }

    #[tool(description = "Open a headless session. `from` must be one of \
        `{\"code\": share code}`, `{\"xml\": build XML}`, `{\"saved_build\": saved build path}`, \
        or `{\"new\": \"poe1\" | \"poe2\"}`. pobrs does not fetch URLs. Returns the new session.")]
    async fn open_session(
        &self,
        Parameters(params): Parameters<OpenSessionParams>,
    ) -> Answer<SessionInfo> {
        self.run(move |tools| tools.open_session(&params.from))
            .await
    }

    #[tool(
        description = "Close a headless session. Fails on window sessions—only the user can \
        close an app window."
    )]
    async fn close_session(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<ClosedSession> {
        self.run(move |tools| tools.close_session(&params.session))
            .await
    }

    #[tool(
        description = "Get a build's summary: game, class, ascendancy, level, passive points, \
        main skill, sidebar stats, and warnings. Pass a stat's `breakdown` field to \
        `get_breakdown` for calculation details."
    )]
    async fn get_summary(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<Summary>> {
        self.run(move |tools| tools.get_summary(&params.session))
            .await
    }

    #[tool(
        description = "Get calculated stats by name (such as `Life` or `TotalDPS`). When \
        provided, `filter` matches stat names case-insensitively."
    )]
    async fn get_stats(
        &self,
        Parameters(params): Parameters<StatsParams>,
    ) -> Answer<SessionRead<Stats>> {
        self.run(move |tools| tools.get_stats(&params.session, params.filter.as_deref()))
            .await
    }

    #[tool(
        description = "Explain how pobrs calculated a stat, including calculation steps and \
        contributing modifiers with their sources. Pass a `breakdown` value from `get_summary` \
        (such as `Life`)."
    )]
    async fn get_breakdown(
        &self,
        Parameters(params): Parameters<BreakdownParams>,
    ) -> Answer<SessionRead<Breakdown>> {
        self.run(move |tools| tools.get_breakdown(&params.session, &params.stat))
            .await
    }

    #[tool(
        description = "Get a build's active passive tree: available tree specs, tree version, \
        point counts, allocated nodes with their stats, and jewel sockets."
    )]
    async fn get_tree(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<PassiveTree>> {
        self.run(move |tools| tools.get_tree(&params.session)).await
    }

    #[tool(
        description = "Get a build's items: item sets, equipped slots in the active set, and \
        each item's Path of Building item text."
    )]
    async fn get_items(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<BuildItems>> {
        self.run(move |tools| tools.get_items(&params.session))
            .await
    }

    #[tool(
        description = "Get a build's skills: skill sets, main skill group, and each socket \
        group in the active set along with its gems."
    )]
    async fn get_skills(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<Skills>> {
        self.run(move |tools| tools.get_skills(&params.session))
            .await
    }

    #[tool(
        description = "Get a build's configuration: config sets, active options, default values \
        for unset numeric options, and custom modifiers."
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
        description = "Search game data for a session's game: `gem` (by name), `unique` (by \
        name or base), `base` (by name), `node` (passive nodes in the build's tree version, by \
        name or stat), or `mod` (item modifiers, by affix name or line). `query` is \
        case-insensitive. `limit` defaults to 20 (max 100)."
    )]
    async fn search_data(
        &self,
        Parameters(params): Parameters<SearchParams>,
    ) -> Answer<SessionRead<SearchResults>> {
        self.run(move |tools| tools.search_data(&params)).await
    }
}

#[tool_router(router = edit_router)]
impl PobMcp {
    #[tool(
        description = "Preview stat changes from a list of edits on a copy of the build without \
        modifying it. Each edit specifies an `op`: `allocate_nodes` and `deallocate_nodes` \
        (`nodes`: node IDs or names; `allocate_nodes` paths via the shortest route like clicking \
        in the Tree tab, and fails if unreachable), `set_level`, `set_class`, `set_ascendancy`, \
        `set_character_choices`, `add_skill_group`, `remove_skill_group`, `add_gem`, \
        `remove_gem`, `replace_gem`, `set_gem`, `set_main_skill`, `equip_item` (`slot`, \
        `item_text`), `unequip_slot`, `set_config` (`key`, `value`), `set_custom_modifiers`, and \
        `set_notes`. Reference a skill group as `{\"index\": 1-based position, \"label\": label}` \
        matching `get_skills` (fails if the label differs), and a gem by its 1-based index. \
        Returns the resulting sidebar stat diffs and the build version evaluated."
    )]
    async fn evaluate_edits(
        &self,
        Parameters(params): Parameters<EvaluateEditsParams>,
    ) -> Answer<SessionRead<StatChanges>> {
        self.run(move |tools| tools.evaluate_edits(&params.session, &params.edits))
            .await
    }

    #[tool(
        description = "Apply edits to a build as a single undo step (same edit format as \
        `evaluate_edits`). `expected` must match the `generation` and `revision` from your last \
        read; if the build changed since then, the call fails with a conflict error and makes no \
        changes. If any edit fails, the entire batch is rolled back. `label` describes the \
        change for the user. Returns the sidebar stat diffs and the new build version."
    )]
    async fn apply_edits(
        &self,
        Parameters(params): Parameters<ApplyEditsParams>,
    ) -> Answer<SessionRead<StatChanges>> {
        self.run(move |tools| tools.apply_edits(&params)).await
    }

    #[tool(description = "Undo the last edit to a build (including user edits).")]
    async fn undo(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<History>> {
        self.run(move |tools| tools.undo(&params.session)).await
    }

    #[tool(description = "Redo the last undone edit to a build.")]
    async fn redo(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<History>> {
        self.run(move |tools| tools.redo(&params.session)).await
    }

    #[tool(
        description = "Replace a session's build from `code` (a Path of Building share code) or \
        `xml` (build XML). pobrs does not fetch URLs. Importing clears the previous undo history \
        and fails if a window would lose an unsaved build. `replace_unsaved` allows it for the \
        build that the window shows; use it only when the user agreed. Returns the updated \
        session."
    )]
    async fn import_build(
        &self,
        Parameters(params): Parameters<ImportBuildParams>,
    ) -> Answer<SessionInfo> {
        self.run(move |tools| tools.import_build(&params)).await
    }

    #[tool(
        description = "Save a session's build to the pobrs build library. `name` is the target \
        path without `.xml` (for example, `Folder/My Build`); omit `name` to save to the build's \
        existing path. Never overwrites a different saved build. Returns the updated session."
    )]
    async fn save_build(
        &self,
        Parameters(params): Parameters<SaveBuildParams>,
    ) -> Answer<SessionInfo> {
        self.run(move |tools| tools.save_build(&params)).await
    }
}

#[tool_router(router = analysis_router)]
impl PobMcp {
    #[tool(
        description = "Rank passive nodes by their stat impact when allocated or unallocated, \
        matching the Tree tab's Power Report. `stat` can be `Offense/Defense` or any stat name \
        from `get_stats` (such as `Life`, `FullDPS`, or `MinionLife`); unknown names score 0. \
        In PoE 2, only nodes within 5 points of the allocated tree are evaluated. `top_n` \
        defaults to 20 (max 100). May take a few seconds."
    )]
    async fn node_power(
        &self,
        Parameters(params): Parameters<NodePowerParams>,
    ) -> Answer<SessionRead<NodePower>> {
        self.run(move |tools| tools.node_power(&params)).await
    }

    #[tool(
        description = "Rank candidate gems for a new slot in a skill group by stat impact \
        (including compatible support gems and build-wide active skills like auras). `group` is \
        `{\"index\": 1-based position, \"label\": label}` matching `get_skills`. A support is \
        measured on the skill of its own group when that group has damage for the stat, and else \
        on the main skill of the build. An active gem is measured on the main skill of the build. \
        `stat` defaults to `combined_dps`. May take a few seconds."
    )]
    async fn gem_ranking(
        &self,
        Parameters(params): Parameters<GemRankingParams>,
    ) -> Answer<SessionRead<GemRanking>> {
        self.run(move |tools| tools.gem_ranking(&params)).await
    }

    #[tool(
        description = "Rank unallocated passive notables as an amulet anoint (PoE 1) or instill \
        (PoE 2), replacing the equipped amulet's first anoint. `top_n` defaults to 20 (max 100). \
        May take a few seconds."
    )]
    async fn anoint_ranking(
        &self,
        Parameters(params): Parameters<AnointRankingParams>,
    ) -> Answer<SessionRead<AnointRanking>> {
        self.run(move |tools| tools.anoint_ranking(&params)).await
    }

    #[tool(
        description = "Compare a session's build against another build and return differing \
        sidebar stats, matching the Compare tab's Summary view. `with` is `{\"session\": ID}` \
        or `{\"code\": share code}`. pobrs does not fetch URLs, and this does not modify the \
        Compare tab."
    )]
    async fn compare(
        &self,
        Parameters(params): Parameters<CompareParams>,
    ) -> Answer<SessionRead<Comparison>> {
        self.run(move |tools| tools.compare(&params)).await
    }
}

#[tool_handler(router = self.tool_router)]
#[expect(
    clippy::unused_async_trait_impl,
    reason = "the tool_handler macro writes async trait functions that do not await"
)]
impl ServerHandler for PobMcp {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_resources_subscribe()
            .enable_resources_list_changed()
            .build();
        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new("pobrs", env!("CARGO_PKG_VERSION")))
            .with_instructions(format!(
                "{INSTRUCTIONS} {}",
                self.tools.number_format().instructions()
            ))
    }

    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        Ok(resources::list(&self.sessions))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        let sessions = self.sessions.clone();
        // The export waits for the session lock.
        tokio::task::spawn_blocking(move || resources::read(&sessions, &request.uri))
            .await
            .map_err(|error| McpError::internal_error(error.to_string(), None))?
            .map(Into::into)
    }

    async fn subscribe(
        &self,
        request: SubscribeRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        resources::require_build_uri(&request.uri)?;
        self.subscribed.add(request.uri);
        Ok(())
    }

    async fn unsubscribe(
        &self,
        request: UnsubscribeRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        self.subscribed.remove(&request.uri);
        Ok(())
    }

    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        tokio::spawn(notifications::notify_connection(
            self.changes.clone(),
            context.peer,
            self.subscribed.clone(),
        ));
    }

    fn accepted_subscription_filter(
        &self,
        requested: &SubscriptionFilter,
    ) -> Option<SubscriptionFilter> {
        Some(notifications::accepted_filter(requested))
    }

    async fn listen(&self, context: SubscriptionContext) -> Result<(), McpError> {
        notifications::listen(self.changes.clone(), context).await
    }
}
