//! `PoE` 1 unique flavour text extraction (ports upstream `Export/Scripts/flavourText.lua`).

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::{GameFiles, SpecSchema};

use super::stash_row_name_and_visual_id;
use crate::extract::tables::{col_str, read_table};
use crate::game_data::FlavourTextDef;

/// Forced `(id, name)` pairs emitted ahead of `UniqueStashLayout` entries in upstream order.
/// Keeps the `#505b` selection order where the first entry for a duplicate unique name wins.
const FORCED_NAME_LIST: &[(&str, &str)] = &[
    ("UniqueOneHandAxe5", "Jack, the Axe"),
    ("UniqueBootsDIY", "Doryani's Delusion"),
    ("UniqueGlovesStrDex9", "Tombfist"),
    ("UniqueAmulet45", "Impresence"),
    ("UniqueAmuletVictor1", "Talisman of the Victor"),
    ("UniqueStaff8", "Agnerod South"),
    ("UniqueStaff8", "Agnerod North"),
    ("UniqueStaff8", "Agnerod West"),
    ("Ring11", "Gifts from Above"),
    ("Ring12", "Death Rush"),
    ("Ring13", "Shavronne's Revelation"),
    ("Belt5", "Auxium"),
    ("Amulet13", "Daresso's Salute"),
    ("Amulet14", "Voll's Devotion"),
    ("Amulet15", "Victario's Acuity"),
    ("UniqueAmulet27", "Star of Wraeclast"),
    ("UniqueAmulet29x", "Replica Winterheart"),
    ("UniqueJewel82x", "Replica Primordial Might"),
    ("UniqueBootsDex10", "Abberath's Hooves"),
    ("UniqueRing54", "Precursor's Emblem"),
    ("UniqueHelmetStrInt11", "Lightpoacher"),
    ("UniqueBootsDexInt6", "Bubonic Trail"),
    ("UniqueBodyDexInt9", "Shroud of the Lightless"),
    ("UniqueGlovesStrInt6", "Volkuur's Guidance"),
    ("UniqueBootsAtlas1", "Beacon of Madness"),
    ("UniqueBootsAtlas1", "Demigod's Eye"),
    ("UniqueShieldDemigods", "Demigod's Beacon"),
    ("UniqueBootsDemigods1", "Demigod's Stride"),
    ("UniqueBeltDemigods1", "Demigod's Bounty"),
    ("UniqueBodyDemigods", "Demigod's Dominance"),
    ("UniqueHelmetDemigods1", "Demigod's Immortality"),
    ("UniqueQuiver1", "Blackgleam"),
    ("FatedUnique8", "The Signal Fire"),
    ("UniqueBootsStr1", "Windscream"),
    ("FatedUnique35", "Windshriek"),
    ("UniqueBodyDex7", "Briskwrap"),
    ("FatedUnique31", "Wildwrap"),
    ("UniqueShieldInt2", "Matua Tupuna"),
    ("FatedUnique61", "Whakatutuki o Matua"),
    ("UniqueBow8", "Storm Cloud"),
    ("FatedUnique21", "The Tempest"),
    ("UniqueBelt2", "The Magnate"),
    ("FatedUnique46", "The Tactician"),
    ("FatedUnique47", "The Nomad"),
    ("UniqueStaff14", "The Stormheart"),
    ("FatedUnique29", "The Stormwall"),
    ("UniqueTwoHandAxe3", "Limbsplit"),
    ("FatedUnique18", "The Cauteriser"),
    ("UniqueTwoHandSword4", "Queen's Decree"),
    ("FatedUnique25", "Queen's Escape"),
    ("UniqueHelmetDexInt1", "Malachai's Simula"),
    ("FatedUnique43", "Malachai's Awakening"),
    ("UniqueRing2", "Kaom's Sign"),
    ("FatedUnique1", "Kaom's Way"),
    ("UniqueQuiver6", "Hyrri's Bite"),
    ("FatedUnique49", "Hyrri's Demise"),
    ("UniqueGlovesDex1", "Hrimsorrow"),
    ("FatedUnique10", "Hrimburn"),
    ("UniqueTwoHandMace2", "Geofri's Baptism"),
    ("FatedUnique52", "Geofri's Devotion"),
    ("UniqueDexHelmet2", "Heatshiver"),
    ("FatedUnique36", "Frostferno"),
    ("UniqueBootsStrDex3", "Dusktoe"),
    ("FatedUnique26", "Duskblight"),
    ("UniqueOneHandSword1", "Redbeak"),
    ("FatedUnique54", "Dreadbeak"),
    ("UniqueBow11", "Doomfletch"),
    ("FatedUnique19", "Doomfletch's Prism"),
    ("UniqueGlovesInt2", "Doedre's Tenure"),
    ("FatedUnique28", "Doedre's Malevolence"),
    ("UniqueBow3", "Death's Harp"),
    ("FatedUnique5", "Death's Opus"),
    ("UniqueTwoHandMace5", "Chober Chaber"),
    ("FatedUnique58", "Chaber Cairn"),
    ("UniqueOneHandMace4", "Cameria's Maul"),
    ("FatedUnique53", "Cameria's Avarice"),
    ("UniqueIntHelmet2", "Asenath's Mark"),
    ("FatedUnique41", "Asenath's Chant"),
    ("UniqueWand8", "Reverberation Rod"),
    ("FatedUnique23", "Amplification Rod"),
    ("UniqueOneHandAxe7", "Dreadarc"),
    ("FatedUnique50", "Dreadsurge"),
    ("UniqueJewel16", "Apparitions"),
    ("UniqueDescentOneHandSword1", "Blood of Summer"),
    ("UniqueDescentOneHandAxe1", "Rust of Winter"),
    ("UniqueDescentOneHandMace1", "Ashes of the Sun"),
    ("UniqueDescentWand1", "Splinter of the Moon"),
    ("UniqueDescentTwoHandSword1", "Thunder of the Dawn"),
    ("UniqueDescentStaff1", "Vestige of Divinity"),
    ("UniqueDescentDagger1", "Fragment of Eternity"),
    ("UniqueDescentBow1", "Relic of the Cycle"),
    ("UniqueDescentClaw1", "Scar of Fate"),
    ("UniqueDescentHelmet1", "Tears of Entropy"),
    ("UniqueDescentShield1", "Remnant of Empires"),
    ("UniqueDescentBelt1", "Chains of Time"),
    ("UniqueDescentQuiver1", "Slivers of Providence"),
    ("FatedUnique57", "The Iron Fortress"),
    ("UniqueBodyStr9", "Iron Heart"),
    ("UniqueOneHandSword10", "The Goddess Unleashed"),
    ("UniqueRapier1", "The Goddess Bound"),
    ("FatedUnique48", "Winterweave"),
    ("UniqueRing28", "Bloodboil"),
    ("FatedUnique27", "Atziri's Reflection"),
    ("UniqueShieldDex3", "Atziri's Mirror"),
    ("Ring11x", "Replica Gifts from Above"),
    ("UniqueOneHandSword36", "Dread Captain's Cutlass"),
    ("UniqueHelmetStrInt26", "Subsume the Source"),
];

const SKIPPED_ID_SUBSTRINGS: [&str; 4] = ["Map", "AlternateArt", "AtlasUpgrade", "HeistQuest"];

pub(super) fn extract(
    files: &GameFiles,
    schema: &SpecSchema,
) -> Result<Vec<FlavourTextDef>, String> {
    let stash_layout = read_table(files, schema, Game::Poe1, "UniqueStashLayout")?;
    let words = read_table(files, schema, Game::Poe1, "Words")?;
    let visuals = read_table(files, schema, Game::Poe1, "ItemVisualIdentity")?;
    let flavour_table = read_table(files, schema, Game::Poe1, "FlavourText")?;

    let mut unique_name_lookup: BTreeMap<String, String> = BTreeMap::new();
    for row in stash_layout.rows() {
        let Some((name, raw_id)) = stash_row_name_and_visual_id(row, &words, &visuals)? else {
            continue;
        };
        let id = normalize_id(&raw_id);
        if SKIPPED_ID_SUBSTRINGS.iter().any(|skip| id.contains(skip)) {
            continue;
        }
        unique_name_lookup.insert(id.to_owned(), name);
    }

    let mut flavour_by_id: HashMap<String, Vec<String>> =
        HashMap::with_capacity(flavour_table.row_count());
    for row in flavour_table.rows() {
        let raw_id = col_str(row, "Id")?;
        let id = normalize_id(&raw_id);
        let text = clean_and_split_flavour_text(&col_str(row, "Text")?);
        flavour_by_id.insert(id.to_owned(), text);
    }

    let mut out = Vec::with_capacity(FORCED_NAME_LIST.len() + unique_name_lookup.len());
    for &(id, name) in FORCED_NAME_LIST {
        if let Some(text) = flavour_by_id.get(id) {
            out.push(FlavourTextDef {
                id: id.to_owned(),
                name: name.to_owned(),
                origin: None,
                text: text.clone(),
            });
        }
    }
    for (id, name) in unique_name_lookup {
        if let Some(text) = flavour_by_id.get(&id) {
            out.push(FlavourTextDef {
                id,
                name,
                origin: None,
                text: text.clone(),
            });
        }
    }
    Ok(out)
}

fn normalize_id(id: &str) -> &str {
    id.trim_end_matches('_')
}

/// Ports upstream `PoE` 1 `cleanAndSplit` for `FlavourText.Text` (shared by `bases` and
/// `flavour_text`).
pub(in crate::extract) fn clean_and_split_flavour_text(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n").replace("<default>", "\n^8");
    let mut lines: Vec<String> = Vec::new();
    for part in normalized.split('\n') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = strip_angle_tags(&unwrap_braces(trimmed));
        let line = cleaned.trim();
        if line.starts_with("^8") && lines.last().is_none_or(|prev| !prev.is_empty()) {
            lines.push(String::new());
        }
        if !line.is_empty() {
            lines.push(line.to_owned());
        }
    }
    lines
}

fn unwrap_braces(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            out.push_str(&after_open[..close]);
            rest = &after_open[close + 1..];
        } else {
            out.push('{');
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

fn strip_angle_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open) = rest.find("<<") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        if let Some(close) = after_open.find(">>") {
            rest = &after_open[close + 2..];
        } else {
            out.push_str("<<");
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}
