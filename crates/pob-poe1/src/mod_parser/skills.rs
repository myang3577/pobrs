//! Skill names inside lines (`skillNameList` and `preSkillNameList`), and the lines that every
//! skill with a gem tag has, derived from the loaded [`GameDataBundle`].

use std::collections::BTreeMap;

use pob_core::mod_db::{KeywordFlags, Mod};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};

use super::modifier::{ModFields, base, inc, skill_mod};
use super::part::{Part, part};
use super::scan::{Captures, LineTable, PatternTable};
use super::tag::{cond, global_effect, skill};
use super::text::pascal;

/// Properties of an active skill gem that unlock additional modifier wordings.
#[derive(Clone, Copy, Default)]
struct SkillKinds(u16);

impl SkillKinds {
    const TOTEM: u16 = 1 << 0;
    const BUFF: u16 = 1 << 1;
    const AURA: u16 = 1 << 2;
    const CURSE: u16 = 1 << 3;
    const MINE: u16 = 1 << 4;
    const TRAP: u16 = 1 << 5;
    const CHAINING: u16 = 1 << 6;
    const BOW: u16 = 1 << 7;
    const PROJECTILE: u16 = 1 << 8;

    const TAG_MASKS: &[(&str, u16)] = &[
        ("totem", Self::TOTEM),
        ("aura", Self::AURA),
        ("herald", Self::AURA),
        ("curse", Self::CURSE),
        ("mine", Self::MINE),
        ("trap", Self::TRAP),
        ("chaining", Self::CHAINING),
        ("bow", Self::BOW),
        ("projectile", Self::PROJECTILE),
    ];

    fn from_gem(gem: &GemDef, granted: &SkillDef) -> Self {
        let mut mask = Self::TAG_MASKS
            .iter()
            .filter(|(wanted, _)| gem.tags.iter().any(|tag| tag == wanted))
            .fold(0, |acc, (_, bit)| acc | bit);
        let is_buff = granted.skill_types.iter().any(|ty| ty == "Buff")
            || granted
                .stat_sets
                .iter()
                .any(|set| set.base_flags.iter().any(|flag| flag == "buff"));
        if is_buff {
            mask |= Self::BUFF;
        }
        Self(mask)
    }

    const fn has(self, mask: u16) -> bool {
        (self.0 & mask) != 0
    }
}

/// Active skill names and their parser properties extracted from `data.gems` and `data.skills`.
fn collect_skills(data: &GameDataBundle) -> Vec<(String, SkillKinds)> {
    let mut skills: BTreeMap<String, SkillKinds> = BTreeMap::new();
    for gem in &data.gems {
        let Some(granted) = data.skill_by_id(&gem.granted_effect_id) else {
            continue;
        };
        if granted.hidden || granted.is_support {
            continue;
        }
        let kinds = SkillKinds::from_gem(gem, granted);
        skills.entry(granted.name.clone()).or_default().0 |= kinds.0;
    }
    skills.into_iter().collect()
}

/// What a skill name in a line stands for.
#[derive(Clone, Copy)]
enum Use {
    /// The line applies to the skill.
    Skill,
    /// The buff of the skill gets the effect of the line.
    Buff,
    /// The line applies while the buff of the skill affects the player.
    Affected,
    /// The line applies after the player cast the curse.
    SelfCast,
}

/// A skill name phrase.
pub(super) struct SkillPhrase {
    name: Box<str>,
    usage: Use,
}

impl SkillPhrase {
    pub(super) fn part(&self) -> Part {
        match self.usage {
            Use::Skill => part().tag(skill(&self.name)),
            Use::Buff => part()
                .tag(global_effect("Buff", ""))
                .for_skills(skill(&self.name)),
            Use::Affected => part().tag(cond(&format!("AffectedBy{}", self.name.replace(' ', "")))),
            Use::SelfCast => part().tag(cond(&format!("SelfCast{}", pascal(&self.name)))),
        }
    }
}

/// Modifier of a line that all skills of one kind have.
type BuildLine = fn(&Captures) -> Mod;

/// A line that names a skill.
pub(super) struct SkillLine {
    name: Box<str>,
    build: BuildLine,
}

impl SkillLine {
    pub(super) fn modifier(&self, captures: &Captures) -> Mod {
        (self.build)(captures).tag(skill(&self.name))
    }
}

/// Dynamic skill name tables built from game data.
pub(super) struct SkillTables {
    pub(super) phrases: PatternTable<SkillPhrase>,
    pub(super) starts: PatternTable<SkillPhrase>,
    pub(super) lines: LineTable<SkillLine>,
    pub(super) skill_count: usize,
}

impl SkillTables {
    /// Builds the skill phrase, start-of-line, and whole-line tables from `data`.
    pub(super) fn from_bundle(data: &GameDataBundle) -> Self {
        let skills = collect_skills(data);
        let phrases = build_phrases(&skills);
        let starts = build_starts(&skills);
        let lines = build_lines(&skills);
        Self {
            phrases,
            starts,
            lines,
            skill_count: skills.len(),
        }
    }
}

fn build_phrases(skills: &[(String, SkillKinds)]) -> PatternTable<SkillPhrase> {
    let mut phrases = vec![(
        " corpse cremation ".to_owned(),
        SkillPhrase {
            name: "Cremation".into(),
            usage: Use::Skill,
        },
    )];
    for (skill_name, kinds) in skills {
        let lower = skill_name.to_lowercase();
        let mut add = |text: String, usage| {
            phrases.push((
                text,
                SkillPhrase {
                    name: skill_name.as_str().into(),
                    usage,
                },
            ));
        };
        add(format!(" {lower} "), Use::Skill);
        if kinds.has(SkillKinds::AURA) {
            add(format!("while affected by {lower}"), Use::Affected);
            add(format!("while using {lower}"), Use::Affected);
        }
        if kinds.has(SkillKinds::CURSE) {
            let text = format!("if you've cast {lower} in the past (%d+) seconds");
            add(text, Use::SelfCast);
        }
    }
    PatternTable::new(phrases.into_iter())
}

fn build_starts(skills: &[(String, SkillKinds)]) -> PatternTable<SkillPhrase> {
    let mut phrases = Vec::new();
    for (skill_name, kinds) in skills {
        let lower = skill_name.to_lowercase();
        let mut add = |text: &str, usage| {
            let phrase = SkillPhrase {
                name: skill_name.as_str().into(),
                usage,
            };
            phrases.push((format!("^{lower} {text}"), phrase));
        };
        for text in ["", "has ?a? ", "deals ", "damage "] {
            add(text, Use::Skill);
        }
        if kinds.has(SkillKinds::TOTEM) {
            add("totem deals ", Use::Skill);
            add("totem grants ", Use::Buff);
        }
        if kinds.has(SkillKinds::BUFF) {
            add("grants ", Use::Buff);
            add("grants a?n? ?additional ", Use::Buff);
        }
    }
    PatternTable::new(phrases.into_iter())
}

fn build_lines(skills: &[(String, SkillKinds)]) -> LineTable<SkillLine> {
    let entries = skills.iter().flat_map(|(skill_name, kinds)| {
        let lower = skill_name.to_lowercase();
        SKILL_LINES
            .iter()
            .filter(move |(mask, _, _)| kinds.has(*mask))
            .map(move |&(_, pattern, build)| {
                let pattern = pattern.replace("{}", &lower);
                (
                    pattern,
                    SkillLine {
                        name: skill_name.as_str().into(),
                        build,
                    },
                )
            })
    });
    LineTable::new(entries)
}

fn chains(count: f64) -> Mod {
    skill_mod(base("ChainCountMax", count))
}

fn projectiles(count: f64) -> Mod {
    skill_mod(base("ProjectileCount", count))
}

fn arrows(count: f64) -> Mod {
    skill_mod(base("ProjectileCount", count).keywords(KeywordFlags::ARROW))
}

/// Skill kind mask, pattern with `{}` for the skill name, and modifier.
static SKILL_LINES: &[(u16, &str, BuildLine)] = &[
    (
        SkillKinds::MINE,
        "{} has (%d+)%% increased throwing speed",
        |c| skill_mod(inc("MineLayingSpeed", c.num(1))),
    ),
    (
        SkillKinds::TRAP,
        "(%d+)%% increased {} throwing speed",
        |c| skill_mod(inc("TrapThrowingSpeed", c.num(1))),
    ),
    (SkillKinds::CHAINING, "{} chains an additional time", |_| {
        chains(1.0)
    }),
    (
        SkillKinds::CHAINING,
        "{} chains an additional (%d+) times",
        |c| chains(c.num(1)),
    ),
    (
        SkillKinds::CHAINING,
        "{} chains (%d+) additional times",
        |c| chains(c.num(1)),
    ),
    (SkillKinds::BOW, "{} fires an additional arrow", |_| {
        arrows(1.0)
    }),
    (SkillKinds::BOW, "{} fires (%d+) additional arrows?", |c| {
        arrows(c.num(1))
    }),
    (
        SkillKinds::PROJECTILE,
        "{} pierces an additional target",
        |_| base("PierceCount", 1.0),
    ),
    (
        SkillKinds::PROJECTILE,
        "{} pierces (%d+) additional targets?",
        |c| base("PierceCount", c.num(1)),
    ),
    (
        SkillKinds::BOW | SkillKinds::PROJECTILE,
        "{} fires an additional projectile",
        |_| projectiles(1.0),
    ),
    (
        SkillKinds::BOW | SkillKinds::PROJECTILE,
        "{} fires (%d+) additional projectiles",
        |c| projectiles(c.num(1)),
    ),
    (
        SkillKinds::BOW | SkillKinds::PROJECTILE,
        "{} fires (%d+) additional shard projectiles",
        |c| projectiles(c.num(1)),
    ),
];
