//! Lines that the parser recognizes as a whole (`specialModList`).

mod buffs;
mod defence;
mod display;
mod effects;
mod gems;
mod items;
mod offence;
mod passives;
mod skills;

use std::sync::LazyLock;

use pob_core::mod_db::Mod;

use super::modifier::{flag, text_list};
use super::scan::Captures;
use super::scan::{Entry, LineTable};
use super::skills::{SkillLine, skill_lines};
use super::text::pascal;

/// A whole-line pattern and the modifiers of the line.
type Special = Entry<fn(&Captures) -> Vec<Mod>>;

#[derive(Clone, Copy)]
enum Line {
    Special(fn(&Captures) -> Vec<Mod>),
    Skill(SkillLine),
    Keystone(&'static str),
}

static LINES: LazyLock<LineTable<Line>> = LazyLock::new(|| {
    let specials = TABLES.into_iter().flatten().copied().flatten();
    let specials = specials.map(|&(key, build)| (key.to_owned(), Line::Special(build)));
    let skills = skill_lines().map(|(key, line)| (key, Line::Skill(line)));
    let keystone = |&name: &&'static str| (name.to_lowercase(), Line::Keystone(name));
    let keystones = KEYSTONES.iter().chain(CLUSTER_KEYSTONES).map(keystone);
    LineTable::new(keystones.chain(specials).chain(skills))
});

/// Modifiers of a line that is in a table as a whole.
pub(super) fn lookup(line: &str) -> Option<Vec<Mod>> {
    let (found, captures) = LINES.find(line)?;
    Some(match found {
        Line::Special(build) => build(&captures),
        Line::Skill(skill) => vec![skill.modifier(&captures)],
        Line::Keystone(name) => {
            let mut mods = vec![text_list("Keystone", name)];
            if !CLUSTER_KEYSTONES.contains(name) {
                mods.push(flag(&format!("Condition:Have{}", pascal(name))));
            }
            mods
        }
    })
}

static TABLES: [&[&[Special]]; 8] = [
    buffs::TABLES,
    defence::TABLES,
    gems::TABLES,
    items::TABLES,
    offence::TABLES,
    passives::TABLES,
    skills::TABLES,
    &[display::DISPLAY],
];

/// Keystones that a line can grant by name.
static KEYSTONES: &[&str] = &[
    "Acrobatics",
    "Ancestral Bond",
    "Arrow Dancing",
    "Arsenal of Vengeance",
    "Avatar of Fire",
    "Bitter Frost",
    "Blood Magic",
    "Bloodsoaked Blade",
    "Call to Arms",
    "Chaos Inoculation",
    "Conduit",
    "Corrupted Soul",
    "Crimson Dance",
    "Divine Flesh",
    "Divine Shield",
    "Doomsday",
    "Eldritch Battery",
    "Elemental Equilibrium",
    "Elemental Overload",
    "Eternal Youth",
    "Ghost Dance",
    "Ghost Reaver",
    "Glancing Blows",
    "Hex Master",
    "Imbalanced Guard",
    "Immortal Ambition",
    "Inner Conviction",
    "Iron Grip",
    "Iron Reflexes",
    "Iron Will",
    "Lethe Shade",
    "Magebane",
    "Mind Over Matter",
    "Minion Instability",
    "Mortal Conviction",
    "Necromantic Aegis",
    "Pain Attunement",
    "Perfect Agony",
    "Phase Acrobatics",
    "Point Blank",
    "Power of Purpose",
    "Precise Technique",
    "Resolute Technique",
    "Roiling Tempest",
    "Runebinder",
    "Solipsism",
    "Supreme Decadence",
    "Supreme Ego",
    "The Agnostic",
    "The Impaler",
    "Transcendence",
    "Unwavering Stance",
    "Vaal Pact",
    "Versatile Combatant",
    "Voracious Flame",
    "Wicked Ward",
    "Wind Dancer",
    "Zealot's Oath",
];

/// Keystones of cluster jewels. Having one is not a condition.
static CLUSTER_KEYSTONES: &[&str] = &[
    "Disciple of Kitava",
    "Hollow Palm Technique",
    "Kineticism",
    "Lone Messenger",
    "Nature's Patience",
    "Pitfighter",
    "Secrets of Suffering",
    "Veteran's Awareness",
];
