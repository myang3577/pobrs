//! The search of the game data of a session: gems, unique items, item bases, passive nodes, and
//! item modifiers.

use pob_build::GameData;
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;
use pob_session::BuildSession;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{SessionRead, ToolError, ToolResult, Tools, serde_name};

/// The result count when the arguments do not give one.
const DEFAULT_LIMIT: usize = 20;
/// The largest result count.
const MAX_LIMIT: usize = 100;

/// The arguments of `search_data`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SearchParams {
    /// ID of the session, for example `w1`. The search reads the game data of the game and the
    /// passive tree version of its build.
    pub(crate) session: String,
    /// What to search.
    pub(crate) kind: SearchKind,
    /// Text that the name or a line of a result contains, ignoring case.
    pub(crate) query: String,
    /// Largest count of results: 20 when absent, at most 100.
    #[serde(default)]
    pub(crate) limit: Option<usize>,
}

/// What `search_data` searches.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SearchKind {
    /// Skill and support gems, by name.
    Gem,
    /// Unique items, by name or base name.
    Unique,
    /// Item bases, by name.
    Base,
    /// Passive tree nodes, by name or stat line.
    Node,
    /// Item modifiers, by affix name or modifier line.
    Mod,
}

/// The results of a search.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SearchResults {
    /// Matching entries of the game data, in game data order.
    pub(crate) results: Vec<SearchResult>,
    /// Whether more entries match than `results` holds.
    pub(crate) truncated: bool,
}

/// An entry of the game data.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct SearchResult {
    /// ID: the gem ID of a gem, the base type ID of a base whose name is not unique, the node ID
    /// of a node, or the modifier ID of a mod. `null` for others.
    pub(crate) id: Option<String>,
    /// Name.
    pub(crate) name: String,
    /// Kind: `active` or `support` for a gem, the item class of a unique or a base, the node kind
    /// of a node, and the affix type, source, and level of a mod.
    pub(crate) category: String,
    /// Text: the tags of a gem, the item text of a unique, the implicit lines of a base, the stat
    /// lines of a node, or the modifier lines of a mod.
    pub(crate) lines: Vec<String>,
}

impl Tools {
    /// Searches the game data of the session of `params`.
    pub(crate) fn search_data(
        &self,
        params: &SearchParams,
    ) -> ToolResult<SessionRead<SearchResults>> {
        let query = params.query.to_lowercase();
        let limit = params.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let contains = |text: &str| text.to_lowercase().contains(&query);
        self.read(&params.session, |session| {
            let game = session.status()?.session_status.active_game;
            let hits = match params.kind {
                SearchKind::Gem => gems(session, game, &contains, limit)?,
                SearchKind::Unique => uniques(session, game, &contains, limit)?,
                SearchKind::Base => bases(session, game, &contains, limit)?,
                SearchKind::Node => {
                    in_game_data(session, game, |_, tree| nodes(tree, &contains, limit))?
                }
                SearchKind::Mod => {
                    in_game_data(session, game, |data, _| mods(data, &contains, limit))?
                }
            };
            Ok(results(hits, limit))
        })
    }
}

/// Up to `limit + 1` results, so that [`results`] can tell whether more match.
type Hits = Vec<SearchResult>;

fn results(mut hits: Hits, limit: usize) -> SearchResults {
    let truncated = hits.len() > limit;
    hits.truncate(limit);
    SearchResults {
        results: hits,
        truncated,
    }
}

/// Runs `search` on the game data and the passive tree of the build of `session`.
fn in_game_data(
    session: &BuildSession,
    game: Game,
    search: impl FnOnce(&GameData, &PassiveTreeData) -> Hits,
) -> ToolResult<Hits> {
    session
        .with_game_tree(game, search)?
        .ok_or(ToolError::NoGameData(game))
}

/// Fails when the game data of `game` is not loaded, so that an empty list means no match.
fn require_game_data(session: &BuildSession, game: Game) -> ToolResult<()> {
    in_game_data(session, game, |_, _| Vec::new()).map(|_| ())
}

fn gems(
    session: &BuildSession,
    game: Game,
    contains: &impl Fn(&str) -> bool,
    limit: usize,
) -> ToolResult<Hits> {
    require_game_data(session, game)?;
    Ok(session
        .list_gems(game)?
        .into_iter()
        .filter(|gem| contains(&gem.name))
        .take(limit + 1)
        .map(|gem| SearchResult {
            id: Some(gem.gem_id),
            name: gem.name,
            category: if gem.is_support { "support" } else { "active" }.to_owned(),
            lines: gem.tags,
        })
        .collect())
}

fn uniques(
    session: &BuildSession,
    game: Game,
    contains: &impl Fn(&str) -> bool,
    limit: usize,
) -> ToolResult<Hits> {
    require_game_data(session, game)?;
    Ok(session
        .list_uniques(game)?
        .into_iter()
        .map(|unique| unique.item)
        .filter(|item| contains(&item.name) || contains(&item.base_name))
        .take(limit + 1)
        .map(|item| SearchResult {
            id: None,
            lines: item.raw.lines().map(str::to_owned).collect(),
            name: item.name,
            category: item.item_type,
        })
        .collect())
}

fn bases(
    session: &BuildSession,
    game: Game,
    contains: &impl Fn(&str) -> bool,
    limit: usize,
) -> ToolResult<Hits> {
    require_game_data(session, game)?;
    Ok(session
        .list_base_items(game)?
        .into_iter()
        .filter(|base| contains(&base.label))
        .take(limit + 1)
        .map(|base| SearchResult {
            id: base.base_type_id,
            name: base.label,
            category: base.item_type,
            lines: base.lines,
        })
        .collect())
}

fn nodes(tree: &PassiveTreeData, contains: &impl Fn(&str) -> bool, limit: usize) -> Hits {
    tree.nodes
        .iter()
        .filter(|node| contains(&node.name) || node.stats.iter().any(|line| contains(line)))
        .take(limit + 1)
        .map(|node| SearchResult {
            id: Some(node.id.to_string()),
            name: node.name.clone(),
            category: serde_name(&node.kind),
            lines: node.stats.clone(),
        })
        .collect()
}

fn mods(data: &GameData, contains: &impl Fn(&str) -> bool, limit: usize) -> Hits {
    data.data
        .item_affixes
        .iter()
        .filter(|affix| {
            contains(&affix.affix_name) || affix.lines.iter().any(|line| contains(line))
        })
        .take(limit + 1)
        .map(|affix| SearchResult {
            id: Some(affix.id.clone()),
            name: affix.affix_name.clone(),
            category: format!(
                "{} ({}), level {}",
                serde_name(&affix.affix_type),
                serde_name(&affix.source),
                affix.level
            ),
            lines: affix.lines.clone(),
        })
        .collect()
}
