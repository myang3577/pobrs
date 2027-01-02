//! The kinds of timeless jewel: their conquerors, seeds, item text, and the notables that they
//! give (`Data/Uniques/jewel.lua`, `FindTimelessJewel` in `TreeTab.lua`).

use pob_core::item::conqueror_display_name;
use pob_data_gen::game_data::{
    GameDataBundle, LegionNodeDef, TimelessConqueror, TimelessConquerorDef, TimelessModRef,
};

/// The `AlternateTreeVersions` id of `Heroic Tragedy`.
const KALGUURAN: &str = "Kalguuran";
/// The `AlternateTreeVersions` id of `Undying Hate`.
pub(super) const ABYSS: &str = "Abyss";

const fn conqueror(
    name: &'static str,
    jewel_type: &'static str,
    index: u8,
) -> TimelessConquerorDef {
    TimelessConquerorDef {
        name,
        jewel_type,
        keystone: (index, 0),
        is_current: true,
    }
}

/// The conquerors with the `ConquerorIndex` of their keystone (`conquerorList` in
/// `ModParser.lua`).
const CONQUERORS: [TimelessConquerorDef; 8] = [
    conqueror("vorana", KALGUURAN, 1),
    conqueror("medved", KALGUURAN, 2),
    conqueror("olroth", KALGUURAN, 3),
    conqueror("amanamu", ABYSS, 1),
    conqueror("kulemak", ABYSS, 2),
    conqueror("kurgal", ABYSS, 3),
    conqueror("tecrod", ABYSS, 4),
    conqueror("ulaman", ABYSS, 5),
];

/// One kind of timeless jewel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelessJewelKind {
    /// The jewel type: the row in `AlternateTreeVersions`.
    pub id: u8,
    /// Name of the unique item.
    pub name: &'static str,
    /// The lowest and the highest item seed.
    pub seeds: (u32, u32),
    /// The `AlternateTreeVersions` id.
    pub(super) jewel_type: &'static str,
    /// Seed line text before the seed, and between the seed and the conqueror name.
    seed_text: (&'static str, &'static str),
    /// The lines between the seed line and `Historic`.
    conquered_by: &'static str,
}

const KINDS: [TimelessJewelKind; 2] = [
    TimelessJewelKind {
        id: 6,
        name: "Heroic Tragedy",
        seeds: (100, 8000),
        jewel_type: KALGUURAN,
        seed_text: ("Remembrancing ", " songworthy deeds by the line of "),
        conquered_by: "Passives in radius are Conquered by the Kalguur",
    },
    TimelessJewelKind {
        id: 7,
        name: "Undying Hate",
        seeds: (79, 30_977),
        jewel_type: ABYSS,
        seed_text: ("Glorifying the defilement of ", " souls in tribute to "),
        conquered_by: "Passives in radius are Conquered by the Abyssals\n\
                       Desecration makes this item unstable",
    },
];

/// The conqueror that `line` names: `Remembrancing N songworthy deeds by the line of <name>` or
/// `Glorifying the defilement of N souls in tribute to <name>`. The seed can be a range.
#[must_use]
pub fn timeless_conqueror(line: &str) -> Option<&'static TimelessConquerorDef> {
    let lower = line.to_lowercase();
    KINDS.iter().find_map(|kind| {
        let (_, name) = lower.split_once(kind.seed_text.1)?;
        kind.conqueror(name)
    })
}

/// All timeless jewel kinds in jewel type order.
#[must_use]
pub fn timeless_jewel_kinds() -> &'static [TimelessJewelKind] {
    &KINDS
}

/// The kind of the jewels that `conqueror` has.
pub(super) fn kind_of(conqueror: &TimelessConquerorDef) -> Option<&'static TimelessJewelKind> {
    KINDS
        .iter()
        .find(|kind| kind.jewel_type == conqueror.jewel_type)
}

impl TimelessJewelKind {
    fn conqueror(&self, name: &str) -> Option<&'static TimelessConquerorDef> {
        let name = name.trim();
        CONQUERORS.iter().find(|known| {
            known.jewel_type == self.jewel_type && known.name.eq_ignore_ascii_case(name)
        })
    }

    /// Returns whether `name` is a conqueror of the kind. Case does not matter.
    #[must_use]
    pub fn has_conqueror(&self, name: &str) -> bool {
        self.conqueror(name).is_some()
    }

    /// The conquerors of the kind for the seed finder.
    #[must_use]
    pub fn conquerors(&self, data: &GameDataBundle) -> Vec<TimelessConqueror> {
        CONQUERORS
            .iter()
            .filter(|known| known.jewel_type == self.jewel_type)
            .map(|known| {
                let (index, version) = known.keystone;
                TimelessConqueror {
                    name: conqueror_display_name(known.name),
                    keystone: data
                        .timeless_keystone(known.jewel_type, index, version)
                        .map(|keystone| keystone.name.clone()),
                }
            })
            .collect()
    }

    /// Unique item text of the jewel with a seed and a conqueror.
    #[must_use]
    pub fn item_text(&self, seed: u32, conqueror: &str) -> String {
        let (before, between) = self.seed_text;
        format!(
            "Rarity: UNIQUE\n{}\nTimeless Jewel\nLimited to: 1 Historic\nRadius: Very Large\n\
             Implicits: 0\n{before}{seed}{between}{}\n{}\nHistoric",
            self.name,
            conqueror_display_name(conqueror.trim()),
            self.conquered_by,
        )
    }

    /// The notables that the jewel gives with their spawn weight, in the order that the client
    /// rolls them.
    pub(super) fn pool<'a>(&self, data: &'a GameDataBundle) -> Vec<(u32, &'a LegionNodeDef)> {
        let notables = data.legion.conquest.pools.get(&self.id);
        notables
            .into_iter()
            .flatten()
            .filter_map(|notable| Some((notable.weight, data.legion.node_by_id(&notable.id)?)))
            .collect()
    }

    /// The notables that the jewel gives, sorted by name and id.
    #[must_use]
    pub fn searchable_mods<'a>(&self, data: &'a GameDataBundle) -> Vec<TimelessModRef<'a>> {
        let mut mods: Vec<_> = self
            .pool(data)
            .into_iter()
            .map(|(_, def)| replacement(def))
            .collect();
        mods.sort_by_key(|found| (&found.def.name, &found.def.id));
        mods
    }
}

/// A Legion passive that replaces a tree passive. Its stats have fixed values.
pub(super) fn replacement(def: &LegionNodeDef) -> TimelessModRef<'_> {
    TimelessModRef {
        def,
        replaces: true,
        rolls: [None, None],
    }
}
