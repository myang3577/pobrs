//! The base items with the same modifiers. A type of item can have several of these pools: the body
//! armours of each attribute have their own modifiers.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use pob_build::{BaseAffixes, BaseItemOption, GameData, base_affixes};
use pob_data_gen::game_data::{BaseItemDef, ClusterJewelSkillDef};

use super::entries::base_key;
use crate::{BuildSession, SessionError};

/// The base items with the same modifiers.
pub(super) struct ModifierPool<'a> {
    pub(super) name: String,
    /// The bases, in the order of the list of bases.
    pub(super) bases: Vec<BaseItemOption>,
    /// The definition of the first base.
    pub(super) def: &'a BaseItemDef,
}

impl ModifierPool<'_> {
    /// The key of the pool: the key of its first base.
    pub(super) fn key(&self) -> String {
        base_key(self.def.base_id.as_deref(), &self.def.name)
    }

    /// The modifiers of the bases, for a cluster jewel those of `skill`.
    pub(super) fn affixes(
        &self,
        game_data: &GameData,
        skill: Option<&ClusterJewelSkillDef>,
    ) -> BaseAffixes {
        base_affixes(game_data, self.def, skill)
    }
}

/// What gives a base its modifiers: the item type, the sub type, the tags that a modifier asks for,
/// and the tags of the influences.
type PoolKey<'a> = (
    &'a str,
    Option<&'a str>,
    BTreeSet<&'a str>,
    BTreeSet<&'a str>,
);

/// The pools of modifiers of the bases in `game_data`.
pub(super) fn pools<'a>(
    session: &BuildSession,
    game_data: &'a GameData,
) -> Result<Vec<ModifierPool<'a>>, SessionError> {
    let data = &game_data.data;
    let asked: HashSet<&str> = data
        .item_affixes
        .iter()
        .flat_map(|affix| {
            affix
                .weight_keys
                .iter()
                .chain(&affix.weight_multiplier_keys)
        })
        .map(String::as_str)
        .collect();
    let defs: HashMap<String, &BaseItemDef> = data
        .bases
        .iter()
        .map(|def| (base_key(def.base_id.as_deref(), &def.name), def))
        .collect();
    let mut pools: BTreeMap<PoolKey<'a>, ModifierPool<'a>> = BTreeMap::new();
    for base in session.list_base_items(game_data.game)? {
        let Some(def) = defs.get(&base_key(base.base_id.as_deref(), &base.name)) else {
            continue;
        };
        let tags = def.tags.iter().map(String::as_str);
        let key = (
            def.item_type.as_str(),
            def.sub_type.as_deref(),
            tags.filter(|tag| asked.contains(tag)).collect(),
            def.influence_tags.values().map(String::as_str).collect(),
        );
        let pool = pools.entry(key).or_insert_with(|| ModifierPool {
            name: String::new(),
            bases: Vec::new(),
            def,
        });
        pool.bases.push(base);
    }
    let mut families: BTreeMap<(&str, Option<&str>), Vec<ModifierPool<'a>>> = BTreeMap::new();
    for ((item_type, sub_type, ..), pool) in pools {
        families
            .entry((item_type, sub_type))
            .or_default()
            .push(pool);
    }
    Ok(families
        .into_iter()
        .flat_map(|((item_type, sub_type), pools)| named(item_type, sub_type, pools))
        .collect())
}

/// Names the `pools` of one type of item. The largest one has the name of the type, and the others
/// the names of their bases.
fn named<'a>(
    item_type: &str,
    sub_type: Option<&str>,
    mut pools: Vec<ModifierPool<'a>>,
) -> Vec<ModifierPool<'a>> {
    pools.sort_by_key(|pool| std::cmp::Reverse(pool.bases.len()));
    let is_only = pools.len() == 1;
    for (index, pool) in pools.iter_mut().enumerate() {
        pool.name = if index == 0 && (is_only || pool.bases.len() > 1) {
            sub_type.map_or_else(
                || item_type.to_owned(),
                |sub_type| format!("{item_type} ({sub_type})"),
            )
        } else {
            names_of(&pool.bases)
        };
    }
    pools
}

/// The names of the first of `bases`, with the number of the others.
fn names_of(bases: &[BaseItemOption]) -> String {
    let names: Vec<&str> = bases.iter().map(|base| base.label.as_str()).collect();
    match names.as_slice() {
        [first, second, _, _, ..] => format!("{first}, {second}, and {} more", names.len() - 2),
        _ => names.join(", "),
    }
}
