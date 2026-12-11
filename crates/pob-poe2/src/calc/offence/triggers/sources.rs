//! Skills that can trigger other skills.

use pob_core::build_xml::GemSpec;
use pob_data_gen::game_data::SkillDef;

use super::{PreparedSkill, SkillInstance, TriggerContext};
use crate::calc::damage::is_elemental;
use crate::calc::offence::hands::{CombinedHandStats, HandResult};
use crate::calc::offence::{SkillEvaluation, evaluate_skill, extra};
use crate::calc::output::CalcOutput;
use crate::calc::skill::{self, MainSkill};

/// Identifies one skill of the build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SkillKey {
    skill: *const SkillDef,
    gem: *const GemSpec,
}

impl SkillKey {
    pub(super) fn new(skill: &SkillDef, gem: Option<&GemSpec>) -> Self {
        Self {
            skill: std::ptr::from_ref(skill),
            gem: gem.map_or(std::ptr::null(), std::ptr::from_ref),
        }
    }
}

/// Use and hit rates of a skill, which set how often it triggers other skills.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc::offence) struct SourceHits {
    /// Uses per second (`Speed`).
    pub speed: f64,
    /// Hits per second of a skill with a fixed hit time (`HitSpeed`).
    pub hit_speed: Option<f64>,
    pub dps_multiplier: f64,
    pub hit_chance: f64,
    pub crit_chance: f64,
    /// Hit chance of both hands when the skill hits with both at the same time.
    pub both_hands_hit_chance: Option<f64>,
    /// Critical hit chance of both hands when the skill hits with both at the same time.
    pub both_hands_crit_chance: Option<f64>,
    /// Average damage before mitigation of a hit, including critical hits.
    pub average_damage: f64,
    /// Average damage before mitigation of a critical hit.
    pub crit_damage: f64,
    /// The hits deal elemental damage.
    pub elemental: bool,
}

/// Chance that at least one hand succeeds.
fn either_hand(main: f64, off: f64) -> f64 {
    100.0 - (100.0 - main) * (100.0 - off) / 100.0
}

/// Damage of both hands: one hit for a skill that combines the hands, else their average.
fn hands_damage(passes: &[HandResult], combines: bool, damage: impl Fn(&HandResult) -> f64) -> f64 {
    let hands: Vec<f64> = passes.iter().map(damage).collect();
    let total: f64 = hands.iter().sum();
    if hands.len() == 2 && hands.iter().all(|damage| *damage > 0.0) && !combines {
        total / 2.0
    } else {
        total
    }
}

impl SourceHits {
    pub(in crate::calc::offence) fn new(
        passes: &[HandResult],
        comb: &CombinedHandStats,
        (combines_hits, double_hits): (bool, bool),
    ) -> Self {
        let both = |stat: fn(&HandResult) -> f64| match passes {
            [main, off] if double_hits => Some(either_hand(stat(main), stat(off))),
            _ => None,
        };
        let average = |hand: &HandResult| -> f64 {
            let crit = hand.crit_chance / 100.0;
            let hit: f64 = hand.hits.stored_hit_avg.iter().sum();
            hand.hits.stored_crit_avg.iter().sum::<f64>() * crit + hit * (1.0 - crit)
        };
        Self {
            speed: comb.speed,
            hit_speed: comb.hit_speed,
            dps_multiplier: comb.dps_multiplier,
            hit_chance: comb.hit_chance,
            crit_chance: comb.crit_chance,
            both_hands_hit_chance: both(|hand| hand.hit_chance),
            both_hands_crit_chance: both(|hand| hand.crit_chance),
            average_damage: hands_damage(passes, combines_hits, average),
            crit_damage: hands_damage(passes, combines_hits, |hand| {
                hand.hits.stored_crit_avg.iter().sum()
            }),
            elemental: passes.iter().any(|hand| {
                (0..hand.hits.stored_hit_avg.len()).any(|index| {
                    is_elemental(index)
                        && hand.hits.stored_hit_avg[index] * hand.hits.normal_mult[index] > 0.0
                })
            }),
        }
    }

    /// Hits per second before the hit chance.
    pub(in crate::calc::offence) fn rate(&self) -> f64 {
        self.hit_speed.unwrap_or(self.speed)
    }

    /// Critical hits per second, as a comparison value.
    pub(super) fn crit_rate(&self) -> f64 {
        self.rate() * self.crit_chance
    }
}

/// Which skills can be the source of a trigger.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SourceRule {
    pub kind: SourceKind,
    /// The skill must hit.
    pub needs_hit: bool,
    /// Skills that only inflict Ailments as though hitting also count.
    pub allow_fake_hit: bool,
    /// Skills that are themselves triggered also count.
    pub allow_triggered: bool,
}

/// Kind of skill that can be the source of a trigger.
#[derive(Debug, Clone, Copy, Default)]
pub(super) enum SourceKind {
    #[default]
    Any,
    MeleeAttack,
    Spell,
    ProjectileAttack,
}

impl SourceKind {
    fn accepts(self, skill: &PreparedSkill<'_>) -> bool {
        match self {
            Self::Any => true,
            Self::MeleeAttack => skill.has_type("Melee") && skill.has_type("Attack"),
            Self::Spell => skill.has_type("Spell"),
            Self::ProjectileAttack => skill.has_type("Projectile") && skill.has_type("Attack"),
        }
    }
}

fn is_triggered(skill: &PreparedSkill<'_>) -> bool {
    skill.data("triggeredByUnique") != 0.0
        || skill.data("triggered") != 0.0
        || skill.has_type("InbuiltTrigger")
        || skill.has_type("Triggered")
}

/// Whether the player cannot use the skill.
pub(super) fn is_disabled(
    ctx: &TriggerContext<'_>,
    main: &MainSkill<'_>,
    skill: &PreparedSkill<'_>,
) -> bool {
    skill.has_flag("disable") || extra::weapon_disabled(&main.skill.id, &skill.setup.types, ctx.env)
}

impl SourceRule {
    fn accepts(
        self,
        ctx: &TriggerContext<'_>,
        main: &MainSkill<'_>,
        skill: &PreparedSkill<'_>,
    ) -> bool {
        let hits = skill.has_type("Attack") || skill.has_type("Damage");
        let used_by_player = !["OtherThingUsesSkill", "UsedByProxy"]
            .iter()
            .any(|kind| skill.has_type(kind))
            && !["totem", "trap", "mine"]
                .iter()
                .any(|flag| skill.has_flag(flag));
        (!self.needs_hit || hits && (self.allow_fake_hit || !skill.has_flag("fakeHit")))
            && (self.allow_triggered || !is_triggered(skill))
            && used_by_player
            && !is_disabled(ctx, main, skill)
            && self.kind.accepts(skill)
    }
}

/// A skill that can trigger another skill.
pub(super) struct Source<'a> {
    pub main: MainSkill<'a>,
    pub skill: PreparedSkill<'a>,
    pub hits: SourceHits,
    /// Outputs of the skill, for its Ailment chances.
    pub out: CalcOutput,
}

impl<'a> TriggerContext<'a> {
    /// Active skills of the build, including the skills of a disabled main socket group, and the
    /// default attacks of the equipped weapons.
    pub(super) fn active_skills(&self) -> impl Iterator<Item = (MainSkill<'a>, Option<&'a str>)> {
        let (doc, data) = (self.doc, self.data);
        let main_group = usize::try_from(doc.meta.main_socket_group)
            .ok()
            .and_then(|index| index.checked_sub(1));
        skill::groups_with_activity(doc)
            .enumerate()
            .filter(move |(index, (_, active))| *active || Some(*index) == main_group)
            .flat_map(move |(_, (group, _))| {
                skill::group_active_skills(group, data).map(|main| (main, group.slot.as_deref()))
            })
            .chain(self.default_attacks().map(|main| (main, Some("Weapon 1"))))
    }

    /// Default attacks that the build has no socket group for. Newer builds save the groups.
    fn default_attacks(&self) -> impl Iterator<Item = MainSkill<'a>> {
        let saved = skill::groups_with_activity(self.doc)
            .any(|(group, _)| group.source.as_deref() == Some("Default Attack"));
        let gear = &self.env.gear;
        (!saved)
            .then(|| {
                skill::weapon_default_attacks(
                    self.data,
                    gear.weapon.as_ref().map(|weapon| weapon.kind.as_str()),
                    gear.offhand.as_ref().map(|weapon| weapon.kind.as_str()),
                    self.env.level,
                )
            })
            .into_iter()
            .flatten()
    }

    /// Skills that can trigger the last skill of `waiting`.
    pub(super) fn sources(
        &self,
        rule: SourceRule,
        waiting: &[SkillKey],
    ) -> impl Iterator<Item = Source<'a>> {
        self.active_skills().filter_map(move |(main, slot)| {
            let instance = SkillInstance {
                main: &main,
                gem: main.gem,
                slot,
            };
            if waiting.contains(&instance.key()) {
                return None;
            }
            let skill = self.prepare(&main, slot);
            if !rule.accepts(self, &main, &skill) {
                return None;
            }
            let trigger = self.resolve_limited(&instance, waiting);
            let mut out = CalcOutput::default();
            let (summary, _) = evaluate_skill(
                self.env,
                &main,
                slot,
                self.data,
                self.constants,
                self.action_speed,
                SkillEvaluation {
                    stats: Some(&mut out),
                    breakdown: None,
                    trigger: trigger.as_ref(),
                },
            );
            Some(Source {
                main,
                skill,
                hits: summary.hits,
                out,
            })
        })
    }
}
