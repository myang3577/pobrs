//! Gem combobox visibility, search ranking, DPS-ranked sorting, and list marks.

use std::cmp::Ordering;
use std::collections::HashMap;

use pob_build::{GemOption, GemRankEntry};
use pob_core::build_xml::{DefaultGemLevel, GemOptions, SupportGemTypes};
use pob_data_gen::game_data::GemListing;
use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};

/// Search rank returned when a gem matches the query, but its name does not start with or
/// contain the whole query text.
pub const TAG_RANK: u8 = 4;
/// Search rank returned when a gem does not match the query.
pub const NO_MATCH: u8 = 5;

/// Optional active/support filter set by the `A` and `S` combobox buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemKindFilter {
    /// Only active gems (`grants_active_skill`).
    Active,
    /// Only support gems (`support`).
    Support,
}

impl GemKindFilter {
    /// Required gem tag for this filter.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Active => "grants_active_skill",
            Self::Support => "support",
        }
    }
}

/// Build Gem Options and character level that govern which gems appear in the combobox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GemVisibility {
    /// Active Gem Options of the build.
    pub options: GemOptions,
    /// Character level of the build (used with [`DefaultGemLevel::CharacterLevel`]).
    pub character_level: u32,
}

/// Ranking entries indexed by `gem_id` plus whether `Sort gems by DPS` is enabled.
#[derive(Debug, Clone, Default)]
pub struct GemSort<'a> {
    /// Rank entries by `gem_id`.
    pub entries: HashMap<&'a str, &'a GemRankEntry>,
    /// Whether to sort by descending delta after compatible supports.
    pub by_dps: bool,
}

impl<'a> GemSort<'a> {
    /// Builds a lookup table from ranked entries.
    #[must_use]
    pub fn from_entries(entries: &'a [GemRankEntry], by_dps: bool) -> Self {
        Self {
            entries: entries
                .iter()
                .map(|entry| (entry.gem_id.as_str(), entry))
                .collect(),
            by_dps,
        }
    }
}

/// Kind of mark shown on the right edge of a gem combobox row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemMarkKind {
    /// Compatible support gem (`✓`).
    Check,
    /// Active gem with global effect (`+`).
    Plus,
}

/// Direction of a gem's ranked stat delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemMarkDirection {
    /// Positive delta (`> 0`).
    Positive,
    /// Negative delta (`< 0`).
    Negative,
    /// Zero delta (`== 0`).
    Neutral,
}

/// Visual mark on a gem combobox row once ranking results arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GemMark {
    /// Check mark or plus sign.
    pub kind: GemMarkKind,
    /// Delta sign for color styling.
    pub direction: GemMarkDirection,
}

/// Whether `gem` is visible under `visibility` (upstream `PopulateGemList` and `FilterSupport`).
#[must_use]
pub fn is_listed(gem: &GemOption, visibility: GemVisibility) -> bool {
    if gem.listing == GemListing::Legacy && !visibility.options.show_legacy_gems {
        return false;
    }
    if visibility.options.default_gem_level == DefaultGemLevel::CharacterLevel
        && gem.level_requirement > visibility.character_level
    {
        return false;
    }
    match visibility.options.show_support_gem_types {
        SupportGemTypes::All => true,
        SupportGemTypes::Exceptional => gem.is_exceptional,
        SupportGemTypes::Lineage => !gem.is_support || gem.is_exceptional,
        SupportGemTypes::Normal => !(gem.is_support && gem.is_exceptional),
    }
}

/// Gems offered by the combobox before search filtering: excludes imbued-only gems, applies
/// [`is_listed`], and optionally filters by [`GemKindFilter`].
#[must_use]
pub fn offered_gems(
    gems: &[GemOption],
    kind: Option<GemKindFilter>,
    visibility: GemVisibility,
) -> Vec<&GemOption> {
    gems.iter()
        .filter(|gem| {
            gem.listing != GemListing::Imbued
                && is_listed(gem, visibility)
                && kind.is_none_or(|filter| gem.tags.iter().any(|tag| tag == filter.tag()))
        })
        .collect()
}

/// The fields of the gem search: `name:` and `tag:`.
const SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["name", "tag"],
    flags: &[],
};

/// The short names of gem tags that a search can use, such as `tag:aoe`.
const TAG_ALIASES: [(&str, &str); 2] = [("area", "aoe"), ("grants_active_skill", "active")];

/// A gem as the search sees it: its name, then its tags and their short names.
struct GemSubject<'a>(&'a GemOption);

impl Subject for GemSubject<'_> {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let gem = self.0;
        let name = field != Some("tag") && test.matches(&gem.name);
        let tags = || {
            gem.tags.iter().any(|tag| {
                test.matches(tag)
                    || TAG_ALIASES
                        .iter()
                        .any(|&(full, alias)| full == tag && test.matches(alias))
            })
        };
        name || (field != Some("name") && tags())
    }
}

fn is_abbreviation(letters: &str, name: &str) -> bool {
    let words: Vec<&str> = name.split(' ').collect();
    if words.len() != letters.chars().count() {
        return false;
    }
    words.iter().zip(letters.chars()).all(|(word, ch)| {
        word.len() >= 2 && word.bytes().all(|b| b.is_ascii_lowercase()) && word.starts_with(ch)
    })
}

fn name_rank(name: &str, term: &str) -> Option<u8> {
    let search = term.trim_start();
    if name == search {
        Some(0)
    } else if is_abbreviation(search, name) {
        Some(1)
    } else if name.starts_with(search) {
        Some(2)
    } else if format!(" {name}").contains(term) {
        Some(3)
    } else {
        None
    }
}

/// Computes the search rank of `gem` for `query`, a query of the text `text` (lower comes
/// first; [`NO_MATCH`] excludes it).
///
/// A gem matches the query by its name and tags (`name:` and `tag:` limit a word), or when the
/// text is the abbreviation of its name. A name that is the text, its abbreviation, starts with
/// it, or contains it ranks first, in this order.
#[must_use]
pub fn search_rank(gem: &GemOption, query: &SearchQuery, text: &str) -> u8 {
    let text = text.trim().to_ascii_lowercase();
    let rank = name_rank(&gem.name.to_ascii_lowercase(), &text);
    if rank == Some(1) || query.matches(&GemSubject(gem)) {
        rank.unwrap_or(TAG_RANK)
    } else {
        NO_MATCH
    }
}

fn can_support(gem: &GemOption, sort: &GemSort<'_>) -> bool {
    sort.entries
        .get(gem.gem_id.as_str())
        .is_some_and(|entry| entry.is_support)
}

fn delta_of(gem: &GemOption, sort: &GemSort<'_>) -> f64 {
    sort.entries
        .get(gem.gem_id.as_str())
        .and_then(|entry| entry.delta)
        .unwrap_or(0.0)
}

fn compare_gems(left: &GemOption, right: &GemOption, sort: &GemSort<'_>) -> Ordering {
    can_support(right, sort)
        .cmp(&can_support(left, sort))
        .then_with(|| {
            if sort.by_dps {
                delta_of(right, sort).total_cmp(&delta_of(left, sort))
            } else {
                Ordering::Equal
            }
        })
        .then_with(|| left.name.as_bytes().cmp(right.name.as_bytes()))
}

/// Filters `gems` by `query` and sorts them by search rank, support compatibility, DPS delta, and
/// byte-order name.
#[must_use]
pub fn order_gems<'a>(
    gems: &[&'a GemOption],
    query: &str,
    sort: &GemSort<'_>,
) -> Vec<&'a GemOption> {
    let parsed = SearchQuery::parse_with(query, &SYNTAX);
    let mut ranked: Vec<(u8, &'a GemOption)> = gems
        .iter()
        .filter_map(|&gem| {
            let rank = search_rank(gem, &parsed, query);
            (rank < NO_MATCH).then_some((rank, gem))
        })
        .collect();
    ranked.sort_by(|(l_rank, left), (r_rank, right)| {
        l_rank
            .cmp(r_rank)
            .then_with(|| compare_gems(left, right, sort))
    });
    ranked.into_iter().map(|(_, gem)| gem).collect()
}

/// Returns the list-row mark (`✓` or `+` with direction) for `gem` when ranked.
#[must_use]
pub fn gem_mark(gem: &GemOption, sort: &GemSort<'_>) -> Option<GemMark> {
    let entry = sort.entries.get(gem.gem_id.as_str())?;
    let delta = entry.delta?;
    let kind = if entry.is_support {
        GemMarkKind::Check
    } else {
        GemMarkKind::Plus
    };
    let direction = if delta > 0.0 {
        GemMarkDirection::Positive
    } else if delta < 0.0 {
        GemMarkDirection::Negative
    } else {
        GemMarkDirection::Neutral
    };
    Some(GemMark { kind, direction })
}

#[cfg(test)]
mod tests {
    use pob_build::{GemOption, GemRankEntry};
    use pob_core::build_xml::{DefaultGemLevel, GemOptions, SupportGemTypes};
    use pob_data_gen::game_data::GemListing;

    use super::{
        GemKindFilter, GemMark, GemMarkDirection, GemMarkKind, GemSort, GemVisibility, NO_MATCH,
        SYNTAX, TAG_RANK, gem_mark, is_listed, offered_gems, order_gems, search_rank,
    };
    use pob_format::search::SearchQuery;

    fn gem(name: &str, id: &str, is_support: bool, tags: &[&str]) -> GemOption {
        GemOption {
            name: name.to_owned(),
            gem_id: id.to_owned(),
            base_id: id.to_owned(),
            skill_id: id.to_owned(),
            is_support,
            color: "int".to_owned(),
            default_level: 20,
            level_requirement: 1,
            is_exceptional: false,
            tags: tags.iter().map(|t| (*t).to_owned()).collect(),
            listing: GemListing::Listed,
            can_imbue: false,
        }
    }

    #[test]
    fn ranks_exact_abbreviation_prefix_substring_and_tags() {
        let ctf = gem(
            "Cold to Fire Support",
            "ctf",
            true,
            &["support", "fire", "cold"],
        );
        let fireball = gem(
            "Fireball",
            "fb",
            false,
            &["grants_active_skill", "fire", "area"],
        );
        let rank = |gem: &GemOption, text: &str| {
            search_rank(gem, &SearchQuery::parse_with(text, &SYNTAX), text)
        };
        assert_eq!(rank(&fireball, "fireball"), 0);
        assert_eq!(rank(&ctf, "ctfs"), 1);
        assert_eq!(rank(&fireball, "fire"), 2);
        assert_eq!(rank(&ctf, "fire"), 3);
        assert_eq!(rank(&fireball, "fire tag:aoe -tag:cold"), TAG_RANK);
        assert_eq!(rank(&ctf, "tag:fire -tag:cold"), NO_MATCH);
        assert_eq!(rank(&fireball, "aoe"), TAG_RANK);
        assert_eq!(rank(&fireball, "(ball|wave) -name:cold"), TAG_RANK);
        assert_eq!(rank(&ctf, "name:support"), TAG_RANK);
    }

    #[test]
    fn applies_visibility_kind_filter_and_dps_ordering() {
        let mut legacy = gem("Legacy", "leg", false, &["grants_active_skill"]);
        legacy.listing = GemListing::Legacy;
        let mut imbued = gem("Imbued", "imb", true, &["support"]);
        imbued.listing = GemListing::Imbued;
        let mut high_req = gem("HighReq", "hr", false, &["grants_active_skill"]);
        high_req.level_requirement = 70;
        let mut lineage = gem("Lineage Sup", "lin", true, &["support"]);
        lineage.is_exceptional = true;
        let normal_sup = gem("Normal Sup", "ns", true, &["support"]);
        let active = gem("Arc", "arc", false, &["grants_active_skill"]);

        let all = vec![legacy, imbued, high_req, lineage, normal_sup, active];
        let vis = GemVisibility {
            options: GemOptions {
                default_gem_level: DefaultGemLevel::CharacterLevel,
                show_support_gem_types: SupportGemTypes::Lineage,
                show_legacy_gems: false,
                ..GemOptions::default()
            },
            character_level: 50,
        };
        assert!(!is_listed(&all[0], vis));
        assert!(!is_listed(&all[2], vis));
        let offered = offered_gems(&all, None, vis);
        let names: Vec<&str> = offered.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Lineage Sup", "Arc"]);

        let supports_only = offered_gems(&all, Some(GemKindFilter::Support), vis);
        assert_eq!(supports_only.len(), 1);

        let ranks = vec![
            GemRankEntry {
                gem_id: "lin".to_owned(),
                name: "Lineage Sup".to_owned(),
                is_support: true,
                delta: Some(120.0),
            },
            GemRankEntry {
                gem_id: "arc".to_owned(),
                name: "Arc".to_owned(),
                is_support: false,
                delta: Some(-5.0),
            },
        ];
        let sort = GemSort::from_entries(&ranks, true);
        let ordered = order_gems(&offered, "", &sort);
        assert_eq!(ordered[0].gem_id, "lin");
        assert_eq!(
            gem_mark(ordered[0], &sort),
            Some(GemMark {
                kind: GemMarkKind::Check,
                direction: GemMarkDirection::Positive,
            })
        );
        assert_eq!(
            gem_mark(ordered[1], &sort),
            Some(GemMark {
                kind: GemMarkKind::Plus,
                direction: GemMarkDirection::Negative,
            })
        );
    }
}
