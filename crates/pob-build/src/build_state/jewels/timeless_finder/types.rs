//! Requests and results of the timeless jewel seed finder.

/// One conqueror of a timeless jewel type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessConquerorOption {
    /// Conqueror name as the item shows it, for example `Doryani`.
    pub name: String,
    /// Keystone that the conqueror gives. Only Abyss Zorath gives none.
    pub keystone: Option<String>,
    /// Variant label: the name, then the keystone in parentheses when there is one.
    pub variant_text: String,
    /// True when the finder can read the seeds. In `PoE` 1, the lookup table of the jewel type must
    /// be in the timeless data directory.
    pub searchable: bool,
}

/// One timeless jewel type (`timelessJewelTypes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessJewelTypeOption {
    /// Jewel type: the row in `AlternateTreeVersions`, or an Abyss jewel of `PoE` 1.
    pub id: u8,
    /// Display name of the type, for example `Glorious Vanity` or `Abyss Tecrod`.
    pub name: String,
    /// Name of the unique item.
    pub item_name: String,
    /// Lowest item seed.
    pub seed_min: u32,
    /// Highest item seed.
    pub seed_max: u32,
    /// Difference between two item seeds: 20 for Elegant Hubris, else 1.
    pub seed_step: u32,
    /// Conquerors of the type.
    pub conquerors: Vec<TimelessConquerorOption>,
}

/// One jewel socket of the passive tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessSocketOption {
    /// Socket node id.
    pub node_id: u32,
    /// Display label: the socket id, and the nearest keystone or area name when known.
    pub label: String,
    /// True when the active spec allocates the socket.
    pub allocated: bool,
    /// Number of notables in the radius of the jewel.
    pub notables_in_radius: usize,
    /// Number of allocated notables in the radius of the jewel.
    pub allocated_notables_in_radius: usize,
    /// Name of the jewel in the socket, if any.
    pub current_jewel: Option<String>,
    /// Allocated notables in the radius of the jewel, by name. Militant Faith can protect them.
    pub allocated_notables: Vec<TimelessNodeOption>,
}

/// A passive that the finder can protect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessNodeOption {
    /// Tree passive id.
    pub node_id: u32,
    /// Name of the passive.
    pub name: String,
}

/// One Legion passive that a timeless jewel type can give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessModOption {
    /// Legion passive id (`LegionNodeDef::id`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Stat lines with their roll ranges.
    pub stat_lines: Vec<String>,
    /// True when the passive replaces a tree passive, false when it adds stats.
    pub is_replacement: bool,
    /// True when the first weight of a filter scores the whole passive. Else, each of the first
    /// two stats has a weight for its roll.
    pub has_one_weight: bool,
}

/// Options of the timeless jewel seed finder for the active build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessFinderCatalog {
    /// All timeless jewel types in jewel type order.
    pub jewel_types: Vec<TimelessJewelTypeOption>,
    /// Jewel sockets of the active tree in node id order.
    pub sockets: Vec<TimelessSocketOption>,
    /// Searchable Legion passives of the selected jewel type, sorted by name and id.
    pub searchable_mods: Vec<TimelessModOption>,
    /// Allocated notables of the active ascendancy, by name. Reclaimed Malevolence can protect
    /// them.
    pub ascendancy_notables: Vec<TimelessNodeOption>,
}

/// One Legion passive that the search looks for.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessModFilter {
    /// Legion passive id (`LegionNodeDef::id`).
    pub mod_id: String,
    /// Finite score of each passive that gets the Legion passive (`nodeWeight`). For Glorious
    /// Vanity and the Abyss jewels, this scores each point of the first stat roll.
    pub weight: f64,
    /// For Glorious Vanity and the Abyss jewels, the score of each point of the roll of the
    /// second stat (`nodeWeight2`). Finite. Other jewels ignore it.
    pub second_weight: f64,
    /// Least score of the matches of the filter (`Minimum Node Weight`, the fourth column of
    /// `searchList`). Seeds with a lower score are left out. 0 is no least score. Finite and at
    /// least zero.
    pub min_weight: f64,
}

/// Search of the seeds of a timeless jewel in one socket.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessSeedSearchRequest {
    /// Jewel type: the row in `AlternateTreeVersions`, or an Abyss jewel of `PoE` 1.
    pub jewel_type: u8,
    /// Jewel socket of the active tree.
    pub socket_node_id: u32,
    /// Conqueror for the item text. Seeds change notables in the same way for each conqueror.
    pub conqueror: String,
    /// Legion passives to look for, each id once. With the fallback filters, at least one.
    pub filters: Vec<TimelessModFilter>,
    /// Saved desired IDs without a scoring filter. They still suppress fallback weights.
    pub unweighted_desired_ids: Vec<String>,
    /// Weights of the Legion passives that the desired list leaves out, each id once.
    pub fallback_filters: Vec<TimelessModFilter>,
    /// When true, only the passives that the active spec allocates count (`Filter Nodes`).
    pub allocated_only: bool,
    /// With `allocated_only`, unallocated passives within this many points count too
    /// (`Node Distance`, 0 to 10).
    pub node_distance: u32,
    /// Allocated passives that a seed must not replace. Only Militant Faith and Reclaimed
    /// Malevolence use it, with `allocated_only`.
    pub protected_nodes: Vec<u32>,
    /// Least total score of a seed (`Total Minimum Weight`). `None` keeps every seed that scores.
    /// Finite and at least zero.
    pub total_minimum_weight: Option<f64>,
}

/// Fallback weights of the searchable Legion passives of a jewel type (`Fallback Weight Mode` and
/// `Generate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelessFallbackWeightsRequest {
    /// Jewel type.
    pub jewel_type: u8,
    /// Power stat of the weights (`data.powerStatList`), for example `Life`.
    pub stat: String,
}

/// A tree passive that gets a Legion passive of a filter.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessMatchedNode {
    /// Tree passive id.
    pub node_id: u32,
    /// Name of the tree passive before the change.
    pub original_name: String,
    /// True when the active spec allocates the passive.
    pub allocated: bool,
    /// Legion passive id of the filter.
    pub mod_id: String,
    /// Name of the Legion passive.
    pub mod_name: String,
    /// Rolled stat lines that the seed gives to the passive.
    pub stat_lines: Vec<String>,
    /// True when the Legion passive replaces the tree passive.
    pub is_replacement: bool,
    /// Score of the match: the weight of the filter, with the rolls of the stats for Glorious
    /// Vanity and the Abyss jewels.
    pub weight: f64,
}

/// One seed that matches the filters.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessSeedMatch {
    /// Item seed.
    pub seed: u32,
    /// Sum of the weights of the matches.
    pub total_score: f64,
    /// Number of matches.
    pub matched_count: usize,
    /// Matches in tree passive id order, then filter order.
    pub matches: Vec<TimelessMatchedNode>,
}

/// Result of a timeless jewel seed search.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelessSeedSearchResult {
    /// Jewel type of the search.
    pub jewel_type: u8,
    /// Socket of the search.
    pub socket_node_id: u32,
    /// Number of seeds that the search read.
    pub seeds_scanned: usize,
    /// Number of seeds that match the filters, including those beyond the result limit.
    pub total_matches: usize,
    /// Best seeds: highest score first, then most matches, then lowest seed.
    pub results: Vec<TimelessSeedMatch>,
}

/// Puts a timeless jewel with a seed into a socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyTimelessSeedRequest {
    /// Jewel type: the row in `AlternateTreeVersions`, or an Abyss jewel of `PoE` 1.
    pub jewel_type: u8,
    /// Jewel socket of the active tree.
    pub socket_node_id: u32,
    /// Item seed.
    pub seed: u32,
    /// Conqueror of the jewel type.
    pub conqueror: String,
    /// Whether the jewel goes into the socket when the active spec allocates it (`Socket Jewel`,
    /// `socketAllocate`). Else it only goes into the item list.
    pub socket_jewel: bool,
    /// Militant Faith Devotion dropdown positions, 1 to 17. 1 means Any.
    pub devotion_variants: [u32; 2],
}

/// Result of putting a timeless jewel into a socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelessSeedApplied {
    /// Item id of the jewel.
    pub item_id: u32,
    /// True when the jewel is in the socket. An unallocated socket gets no jewel, and the item
    /// stays in the item list (`FindTimelessJewel`).
    pub socketed: bool,
}
