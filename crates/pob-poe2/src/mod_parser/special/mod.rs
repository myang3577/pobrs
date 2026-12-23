//! Whole lines that name their own modifiers (`specialModList` upstream).

mod ailments;
mod ascendancies;
mod captured;
mod damage;
mod defenses;
mod effects;
mod gear;
mod general;
mod passives;
mod recovery;
mod skills;

use std::sync::LazyLock;

use pob_core::mod_db::Mod;
use pob_data_gen::constants::Poe2GameConstants;

use super::scan::{Captures, Keys, Table};
use super::{ParseResult, ParserTables, gem_level};

/// Makes the modifiers of a whole line from its captures and the client game constants. `None`
/// means that the line is not valid, or that it needs the game constants of a parser without them.
pub(super) type Special = fn(&Captures, Option<&Poe2GameConstants>) -> Option<Vec<Mod>>;

static LINES: LazyLock<Table<Special>> = LazyLock::new(|| {
    Table::new(
        Keys::WholeLine,
        &[
            ailments::BLEEDING_AND_POISON,
            ailments::ELEMENTAL,
            ascendancies::AMAZON_TO_ELEMENTALIST,
            ascendancies::GLADIATOR_TO_LICH,
            ascendancies::MERCENARY_TO_TRICKSTER,
            ascendancies::WARDEN_TO_ORACLE,
            damage::CONVERSION,
            damage::CRIT,
            damage::EXPLOSIONS,
            damage::PROJECTILES,
            damage::STUN_AND_CULLING,
            defenses::ARMOR_AND_BLOCK,
            defenses::DAMAGE_TAKEN,
            effects::BUFFS,
            effects::DEBUFFS,
            effects::SELF_CURSES,
            gear::FLASKS,
            gear::ITEMS,
            gear::ITEM_TEXT,
            gear::JEWELS,
            general::CONDITIONAL,
            general::RESTRICTIONS,
            general::RULES,
            passives::KEYSTONES,
            passives::MASTERIES,
            recovery::GAINS,
            recovery::LEECH_RULES,
            skills::BONUSES,
            skills::LEVELS,
            skills::MINIONS,
            skills::TRAPS_AND_TOTEMS,
        ],
    )
});

/// Parses a whole line. Returns `None` for a line that has no special wording.
pub(super) fn parse_special(tables: &ParserTables, line: &str) -> Option<ParseResult> {
    if is_radius_jewel_line(line) {
        return Some(ParseResult::unparsed(line));
    }
    let named = gem_level::parse_gem_property(line, &tables.skills, &tables.gem_tags)
        .or_else(|| tables.keystones.parse_keystone(line))
        .or_else(|| tables.jewel_radius_lines.parse(line))
        .or_else(|| tables.skills.parse_skill_line(line));
    if let Some(mods) = named {
        return Some(ParseResult::complete(mods));
    }
    let (special, captures) = LINES.whole_line(line)?;
    Some(
        special(&captures, tables.game.as_ref())
            .map_or_else(|| ParseResult::unparsed(line), ParseResult::complete),
    )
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
            || line.starts_with("grants all bonuses of unallocated ")
            || line.ends_with(" grant nothing"));
    grants || changes
}
