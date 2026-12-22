//! Lines that the parser recognizes as a whole (`specialModList`).

mod buffs;
mod defense;
mod display;
mod effects;
mod gems;
mod items;
mod offense;
mod passives;
mod skills;

use std::collections::HashMap;
use std::sync::LazyLock;

use pob_core::mod_db::{Mod, ModValue};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;

use super::modifier::{flag, jewel_data, text_list};
use super::scan::{Captures, Entry, LineTable};
use super::skills::SkillLine;
use super::text::pascal;

/// Builder function for a static whole-line special modifier.
type LineBuilder = fn(&Captures) -> Vec<Mod>;

/// A whole-line pattern and the modifiers of the line.
type Special = Entry<LineBuilder>;

static STATIC_LINES: LazyLock<LineTable<LineBuilder>> = LazyLock::new(|| {
    let specials = TABLES.into_iter().flatten().copied().flatten();
    LineTable::new(specials.map(|&(key, build)| (key.to_owned(), build)))
});

/// Keystones, jewel ring lines, and skill-specific whole-line patterns built from game data.
pub(super) struct DynamicSpecials {
    /// Lowercase keystone name -> `(display_name, is_cluster_keystone)`.
    keystones: HashMap<String, (Box<str>, bool)>,
    /// Lowercase `[only ]affects passives in <size> ring` -> its 1-based radius index.
    rings: HashMap<String, f64>,
    skill_lines: LineTable<SkillLine>,
}

impl DynamicSpecials {
    pub(super) fn empty() -> Self {
        Self {
            keystones: HashMap::new(),
            rings: HashMap::new(),
            skill_lines: LineTable::new(std::iter::empty()),
        }
    }

    pub(super) fn new(
        data: &GameDataBundle,
        trees: &TreeNames,
        skill_lines: LineTable<SkillLine>,
    ) -> Self {
        let mut keystones: HashMap<String, (Box<str>, bool)> = HashMap::new();
        for name in &data.cluster_special_skills.keystones {
            keystones.insert(name.to_lowercase(), (name.as_str().into(), true));
        }
        // Regular tree keystones and timeless jewel keystones grant `Condition:Have<Name>` as
        // well as `Keystone`; inserting them after cluster keystones ensures regular wins.
        for name in &trees.keystones {
            keystones.insert(name.to_lowercase(), (name.as_str().into(), false));
        }
        for node in &data.legion.nodes {
            if node.id.contains("keystone") && !node.name.is_empty() {
                keystones.insert(node.name.to_lowercase(), (node.name.as_str().into(), false));
            }
        }
        Self {
            keystones,
            rings: ring_lines(data),
            skill_lines,
        }
    }

    pub(super) fn keystone_count(&self) -> usize {
        self.keystones.len()
    }

    pub(super) fn is_cluster_keystone(&self, name: &str) -> bool {
        self.keystones
            .get(&name.to_lowercase())
            .is_some_and(|(_, is_cluster)| *is_cluster)
    }
}

/// The lines that name a ring of `data.jewel_radii` (`ModParser.lua` `radiusIndex`), with the
/// 1-based index of the ring.
fn ring_lines(data: &GameDataBundle) -> HashMap<String, f64> {
    let mut lines = HashMap::new();
    for (index, radius) in (1_u32..).zip(&data.jewel_radii) {
        if radius.label != "Variable" {
            continue;
        }
        let size = radius.size.to_lowercase();
        for prefix in ["affects", "only affects"] {
            lines.insert(
                format!("{prefix} passives in {size} ring"),
                f64::from(index),
            );
        }
    }
    lines
}

enum Winner<'a> {
    Keystone(&'a str, bool),
    Ring(f64),
    Static(LineBuilder, Captures),
    Skill(&'a SkillLine, Captures),
}

/// Modifiers of a line that is in a table as a whole.
///
/// Ranks matches by pattern length with priority `(keystone, static special, skill line)`,
/// matching upstream `specialModList`.
pub(super) fn lookup(dynamic: &DynamicSpecials, line: &str) -> Option<Vec<Mod>> {
    let ks_hit = dynamic
        .keystones
        .get(line)
        .map(|(name, is_cluster)| (line.len(), name.as_ref(), *is_cluster));
    let static_hit = STATIC_LINES.find_with_len(line);
    let skill_hit = dynamic.skill_lines.find_with_len(line);

    let mut best: Option<(usize, Winner<'_>)> = None;
    if let Some((len, name, is_cluster)) = ks_hit {
        best = Some((len, Winner::Keystone(name, is_cluster)));
    } else if let Some(&index) = dynamic.rings.get(line) {
        best = Some((line.len(), Winner::Ring(index)));
    }
    if let Some((len, build, caps)) = static_hit
        && best.as_ref().is_none_or(|(best_len, _)| len > *best_len)
    {
        best = Some((len, Winner::Static(*build, caps)));
    }
    if let Some((len, skill, caps)) = skill_hit
        && best.as_ref().is_none_or(|(best_len, _)| len > *best_len)
    {
        best = Some((len, Winner::Skill(skill, caps)));
    }

    match best?.1 {
        Winner::Keystone(name, is_cluster) => {
            let mut mods = vec![text_list("Keystone", name)];
            if !is_cluster {
                mods.push(flag(&format!("Condition:Have{}", pascal(name))));
            }
            Some(mods)
        }
        Winner::Ring(index) => Some(vec![jewel_data("radiusIndex", ModValue::Number(index))]),
        Winner::Static(build, captures) => Some(build(&captures)),
        Winner::Skill(skill, captures) => Some(vec![skill.modifier(&captures)]),
    }
}

static TABLES: [&[&[Special]]; 8] = [
    buffs::TABLES,
    defense::TABLES,
    gems::TABLES,
    items::TABLES,
    offense::TABLES,
    passives::TABLES,
    skills::TABLES,
    &[display::DISPLAY],
];
