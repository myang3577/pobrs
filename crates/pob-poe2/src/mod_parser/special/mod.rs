//! Whole lines that name their own modifiers (`specialModList` upstream).

mod ailments;
mod ascendancies;
pub(super) mod captured;
mod conversion;
mod crit;
mod defences;
mod effects;
mod explosions;
mod flasks;
mod general;
mod item_text;
mod items;
mod jewels;
mod keystones;
mod leech_rules;
mod masteries;
mod minions;
mod projectiles;
mod recovery;
mod skill_bonuses;
mod skills;
mod stun_and_culling;
mod traps_and_totems;

use std::sync::LazyLock;

use pob_core::mod_db::Mod;

use super::keystones::parse_keystone;
use super::scan::{Captures, Keys, Table};
use super::skill_names::parse_skill_line;
use super::{ParseResult, gem_level};

/// Makes the modifiers of a whole line. `None` means that the line is not valid.
pub(super) type Special = fn(&Captures) -> Option<Vec<Mod>>;

static LINES: LazyLock<Table<Special>> = LazyLock::new(|| {
    Table::new(
        Keys::WholeLine,
        &[
            ailments::BLEEDING_AND_POISON,
            ailments::ELEMENTAL,
            ascendancies::AMAZON_TO_GUARDIAN,
            ascendancies::HIEROPHANT_TO_ORACLE,
            conversion::CONVERSION,
            crit::CRIT,
            defences::ARMOUR_AND_BLOCK,
            defences::DAMAGE_TAKEN,
            effects::BUFFS,
            effects::DEBUFFS,
            explosions::EXPLOSIONS,
            flasks::FLASKS,
            general::CONDITIONAL,
            general::RULES,
            item_text::ITEM_TEXT,
            items::ITEMS,
            jewels::JEWELS,
            keystones::KEYSTONES,
            leech_rules::LEECH_RULES,
            masteries::MASTERIES,
            minions::MINIONS,
            projectiles::PROJECTILES,
            recovery::RECOVERY,
            skill_bonuses::SKILL_BONUSES,
            skills::SKILLS,
            stun_and_culling::STUN_AND_CULLING,
            traps_and_totems::TRAPS_AND_TOTEMS,
        ],
    )
});

/// Parses a whole line. Returns `None` for a line that has no special wording.
pub(super) fn parse_special(line: &str) -> Option<ParseResult> {
    if is_radius_jewel_line(line) {
        return Some(ParseResult::unparsed(line));
    }
    let named = gem_level::parse_gem_property(line)
        .or_else(|| parse_keystone(line))
        .or_else(|| parse_skill_line(line));
    if let Some(mods) = named {
        return Some(ParseResult::complete(mods));
    }
    let (special, captures) = LINES.whole_line(line)?;
    Some(special(&captures).map_or_else(|| ParseResult::unparsed(line), ParseResult::complete))
}

/// A line that changes the passive skills in the radius of a jewel (`jewelFuncList` upstream). The
/// passive tree code reads it.
fn is_radius_jewel_line(line: &str) -> bool {
    let grants = line.contains(" passive skills in radius also grant ")
        || line.contains("conquered ") && line.contains(" passive skills also grant ");
    let changes = line.contains(" in radius")
        && (line.contains(" transformed to ")
            || line.contains(" effect of ")
            || line.contains(" also grant ")
            || line.contains(" per ")
            || line.ends_with(" grant nothing"));
    grants || changes
}
