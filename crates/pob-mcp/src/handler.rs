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
const INSTRUCTIONS: &str = "pobrs is a Path of Building app for Path of Exile 1 and 2. Each \
    open build is a session: `w1`, `w2`, ... are the windows of the user, and `s1`, `s2`, ... are \
    sessions without a window that `open_session` opens. Call `list_sessions` first. Each read \
    returns the `generation` and `revision` of the build that it read. `evaluate_edits` \
    calculates the stat changes of edits without a change to the build. `apply_edits` changes \
    the build, and needs the `generation` and `revision` of the last read, so that it does not \
    overwrite a change of the user. A window shows each change of its build at once. \
    `node_power`, `gem_ranking`, and `anoint_ranking` calculate the build many times and can \
    take seconds; they start again when the build changes while they run. `compare` lists the \
    stat differences of two builds. The resource `pobrs://session/<id>/build.xml` is the build \
    XML of a session; subscribe to it to learn of each change of the build, also by the user.";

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

#[tool_router(router = edit_router)]
impl PobMcp {
    #[tool(
        description = "Calculate the stat changes of edits on a copy of a build. The build \
        does not change. `edits` is a list of edits, each with an `op`: `allocate_nodes` and \
        `deallocate_nodes` (`nodes`: node IDs or names; `allocate_nodes` allocates each node \
        with the shortest path to it, as a click on the node in the Tree tab, and fails when no \
        path reaches it), `set_level`, `set_class`, `set_ascendancy`, `set_character_choices`, \
        `add_skill_group`, `remove_skill_group`, `add_gem`, `remove_gem`, `replace_gem`, \
        `set_gem`, `set_main_skill`, `equip_item` (`slot`, `item_text`), `unequip_slot`, \
        `set_config` (`key`, `value`), `set_custom_modifiers`, and `set_notes`. A skill group is \
        `{\"index\": 1-based position, \"label\": label}` as `get_skills` lists it; an edit \
        fails when the label differs. A gem is its 1-based position in the group. When an edit \
        fails, the answer names it. Returns the changes of the sidebar stats and the version \
        of the build that the copy came from."
    )]
    async fn evaluate_edits(
        &self,
        Parameters(params): Parameters<EvaluateEditsParams>,
    ) -> Answer<SessionRead<StatChanges>> {
        self.run(move |tools| tools.evaluate_edits(&params.session, &params.edits))
            .await
    }

    #[tool(
        description = "Apply edits to a build as one undo step. The edits are as in \
        `evaluate_edits`. `expected` is the `generation` and `revision` of the last read of the \
        build; when the build changed after it, the tool fails with a conflict that names the \
        current version, and changes nothing. When an edit fails, no edit changes the build. \
        `label` describes the edits for the user. Returns the changes of the sidebar stats and \
        the new version of the build."
    )]
    async fn apply_edits(
        &self,
        Parameters(params): Parameters<ApplyEditsParams>,
    ) -> Answer<SessionRead<StatChanges>> {
        self.run(move |tools| tools.apply_edits(&params)).await
    }

    #[tool(description = "Undo the last edit of a build, also an edit of the user.")]
    async fn undo(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<History>> {
        self.run(move |tools| tools.undo(&params.session)).await
    }

    #[tool(description = "Apply the last undone edit of a build again.")]
    async fn redo(
        &self,
        Parameters(params): Parameters<SessionParams>,
    ) -> Answer<SessionRead<History>> {
        self.run(move |tools| tools.redo(&params.session)).await
    }

    #[tool(
        description = "Replace the build of a session with a build from `code` (a Path of \
        Building share code) or `xml` (build XML). pobrs does not download links. The undo \
        history of the old build goes. Fails if switching a window's game while its Atlas tree \
        has unsaved changes. Returns the session."
    )]
    async fn import_build(
        &self,
        Parameters(params): Parameters<ImportBuildParams>,
    ) -> Answer<SessionInfo> {
        self.run(move |tools| tools.import_build(&params)).await
    }

    #[tool(
        description = "Save the build of a session in the build library of pobrs. `name` is \
        the path of the saved build without `.xml`, for example `Folder/My Build`; without \
        `name`, the build saves at its own saved path. A save never replaces another saved \
        build. Returns the session."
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
        description = "The power of the passive nodes of a build: the stat change of \
        allocating each unallocated node alone, and of removing each allocated node, as the \
        Power Report of the Tree tab of pobrs shows it. `stat` is `Offense/Defense` or a stat as \
        `get_stats` names it, such as `Life` or `FullDPS`; `MinionLife` measures the life of the \
        minion. A name that is not a stat measures 0 for each node. In PoE 2 only nodes within \
        5 points of the tree get a power. `top_n` is the largest count of nodes in each list: \
        20 by default, at most 100. The calculation can take seconds."
    )]
    async fn node_power(
        &self,
        Parameters(params): Parameters<NodePowerParams>,
    ) -> Answer<SessionRead<NodePower>> {
        self.run(move |tools| tools.node_power(&params)).await
    }

    #[tool(
        description = "Rank the gems for a new gem slot of a skill group: the stat change of \
        adding each support gem that can support the group, and each active gem with an effect \
        on the whole build, such as an aura. `group` is `{\"index\": 1-based position, \
        \"label\": label}` as `get_skills` lists it. `stat` is `combined_dps` by default. The \
        calculation can take seconds."
    )]
    async fn gem_ranking(
        &self,
        Parameters(params): Parameters<GemRankingParams>,
    ) -> Answer<SessionRead<GemRanking>> {
        self.run(move |tools| tools.gem_ranking(&params)).await
    }

    #[tool(
        description = "Rank the notables of the passive tree as the anoint of the amulet \
        (PoE 1) or its instill (PoE 2): the stat change of each notable that the build does \
        not allocate, in place of the first anoint of the equipped amulet. `top_n` is 20 by \
        default, at most 100. The calculation can take seconds."
    )]
    async fn anoint_ranking(
        &self,
        Parameters(params): Parameters<AnointRankingParams>,
    ) -> Answer<SessionRead<AnointRanking>> {
        self.run(move |tools| tools.anoint_ranking(&params)).await
    }

    #[tool(
        description = "Compare the build of a session with another build: the sidebar stats \
        that differ, with the change from the build of the session to the other build, as the \
        Summary view of the Compare tab of pobrs shows it. `with` is `{\"session\": session \
        ID}` or `{\"code\": share code}`. pobrs does not download links. The Compare tab of \
        the session does not change."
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
