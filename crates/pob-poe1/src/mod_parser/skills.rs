//! Skill names inside lines (`skillNameList` and `preSkillNameList`), and the lines that every
//! skill with a gem tag has.

use std::sync::LazyLock;

use pob_core::mod_db::{KeywordFlags, Mod};

use super::modifier::{ModFields, base, inc, skill_mod};
use super::part::{Part, part};
use super::scan::Captures;
use super::scan::PatternTable;
use super::tag::{cond, global_effect, skill};
use super::text::pascal;

/// Every active skill gem and the kinds that its lines depend on.
const SKILLS: &str = include_str!("skills.txt");

/// A skill gem.
#[derive(Clone, Copy)]
struct Skill {
    name: &'static str,
    kinds: &'static str,
}

impl Skill {
    fn is(&self, kind: &str) -> bool {
        self.kinds.split(' ').any(|own| own == kind)
    }
}

fn skills() -> impl Iterator<Item = Skill> {
    SKILLS.lines().map(|line| {
        let (name, kinds) = line.split_once(':').unwrap_or((line, ""));
        Skill {
            name,
            kinds: kinds.trim(),
        }
    })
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
    name: &'static str,
    usage: Use,
}

impl SkillPhrase {
    pub(super) fn part(&self) -> Part {
        match self.usage {
            Use::Skill => part().tag(skill(self.name)),
            Use::Buff => part()
                .tag(global_effect("Buff", ""))
                .for_skills(skill(self.name)),
            Use::Affected => part().tag(cond(&format!("AffectedBy{}", self.name.replace(' ', "")))),
            Use::SelfCast => part().tag(cond(&format!("SelfCast{}", pascal(self.name)))),
        }
    }
}

/// Phrases with a skill name inside a line.
pub(super) static SKILL_PHRASES: LazyLock<PatternTable<SkillPhrase>> = LazyLock::new(|| {
    let mut phrases = vec![(
        " corpse cremation ".to_owned(),
        SkillPhrase {
            name: "Cremation",
            usage: Use::Skill,
        },
    )];
    for skill in skills() {
        let name = skill.name.to_lowercase();
        let mut add = |text: String, usage| {
            let name = skill.name;
            phrases.push((text, SkillPhrase { name, usage }));
        };
        add(format!(" {name} "), Use::Skill);
        if skill.is("aura") {
            add(format!("while affected by {name}"), Use::Affected);
            add(format!("while using {name}"), Use::Affected);
        }
        if skill.is("curse") {
            let text = format!("if you've cast {name} in the past (%d+) seconds");
            add(text, Use::SelfCast);
        }
    }
    PatternTable::new(phrases.into_iter())
});

/// Phrases with a skill name that start a line.
pub(super) static SKILL_STARTS: LazyLock<PatternTable<SkillPhrase>> = LazyLock::new(|| {
    let mut phrases = Vec::new();
    for skill in skills() {
        let name = skill.name.to_lowercase();
        let mut add = |text: &str, usage| {
            let phrase = SkillPhrase {
                name: skill.name,
                usage,
            };
            phrases.push((format!("^{name} {text}"), phrase));
        };
        for text in ["", "has ?a? ", "deals ", "damage "] {
            add(text, Use::Skill);
        }
        if skill.is("totem") {
            add("totem deals ", Use::Skill);
            add("totem grants ", Use::Buff);
        }
        if skill.is("buff") {
            add("grants ", Use::Buff);
            add("grants a?n? ?additional ", Use::Buff);
        }
    }
    PatternTable::new(phrases.into_iter())
});

/// Modifier of a line that all skills of one kind have.
type BuildLine = fn(&Captures) -> Mod;

/// A line that names a skill.
#[derive(Clone, Copy)]
pub(super) struct SkillLine {
    name: &'static str,
    build: BuildLine,
}

impl SkillLine {
    pub(super) fn modifier(self, captures: &Captures) -> Mod {
        (self.build)(captures).tag(skill(self.name))
    }
}

/// The lines that all skills of one kind have, with their patterns.
pub(super) fn skill_lines() -> impl Iterator<Item = (String, SkillLine)> {
    skills().flat_map(|skill| {
        let lines = SKILL_LINES
            .iter()
            .filter(move |(kind, _, _)| skill.is(kind));
        lines.map(move |&(_, pattern, build)| {
            let name = skill.name;
            let pattern = pattern.replace("{}", &name.to_lowercase());
            (pattern, SkillLine { name, build })
        })
    })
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

/// Skill kind, pattern with `{}` for the skill name, and modifier.
static SKILL_LINES: &[(&str, &str, BuildLine)] = &[
    ("mine", "{} has (%d+)%% increased throwing speed", |c| {
        skill_mod(inc("MineLayingSpeed", c.num(1)))
    }),
    ("trap", "(%d+)%% increased {} throwing speed", |c| {
        skill_mod(inc("TrapThrowingSpeed", c.num(1)))
    }),
    ("chaining", "{} chains an additional time", |_| chains(1.0)),
    ("chaining", "{} chains an additional (%d+) times", |c| {
        chains(c.num(1))
    }),
    ("chaining", "{} chains (%d+) additional times", |c| {
        chains(c.num(1))
    }),
    ("bow", "{} fires an additional arrow", |_| arrows(1.0)),
    ("bow", "{} fires (%d+) additional arrows?", |c| {
        arrows(c.num(1))
    }),
    ("projectile", "{} pierces an additional target", |_| {
        base("PierceCount", 1.0)
    }),
    ("projectile", "{} pierces (%d+) additional targets?", |c| {
        base("PierceCount", c.num(1))
    }),
    ("bow", "{} fires an additional projectile", |_| {
        projectiles(1.0)
    }),
    ("bow", "{} fires (%d+) additional projectiles", |c| {
        projectiles(c.num(1))
    }),
    ("bow", "{} fires (%d+) additional shard projectiles", |c| {
        projectiles(c.num(1))
    }),
    ("projectile", "{} fires an additional projectile", |_| {
        projectiles(1.0)
    }),
    ("projectile", "{} fires (%d+) additional projectiles", |c| {
        projectiles(c.num(1))
    }),
    (
        "projectile",
        "{} fires (%d+) additional shard projectiles",
        |c| projectiles(c.num(1)),
    ),
];
