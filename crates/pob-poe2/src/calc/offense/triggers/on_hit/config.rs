//! Trigger rules of skills triggered by another player skill.

use super::super::sources::SourceKind;

/// How the source of a trigger is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Best {
    /// The skill with the highest rate.
    Fastest,
    /// The skill with the most critical hits.
    Critical,
    /// The skill with the most critical hits that deal elemental damage.
    ElementalCritical,
}

/// What triggers a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Event {
    /// A hit of the source.
    Hit,
    /// A critical hit of the source.
    CriticalHit,
    /// The use of the source, so its hits do not matter.
    Use,
    CurseRemoved,
    FrogSpawn,
}

impl Event {
    pub(super) fn on_use(self) -> bool {
        matches!(self, Self::Use | Self::CurseRemoved | Self::FrogSpawn)
    }
}

/// Chance to trigger a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Chance {
    /// The skill has no chance of its own.
    Always,
    /// `TriggerChance` modifiers.
    Modifiers,
    /// Each stat set has a share that is proportional to its attribute.
    Attribute,
}

/// How a skill is triggered.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc::offense::triggers) struct TriggerConfig {
    pub(super) best: Best,
    pub(super) kind: SourceKind,
    pub(super) event: Event,
    pub(super) chance: Chance,
    /// The triggered skill keeps hitting for its duration and overlaps earlier triggers.
    pub(super) overlaps: bool,
    /// Only skills that the gem of the triggered skill supports can trigger it.
    pub(super) from_support: bool,
    /// Skills that are themselves triggered can trigger it.
    pub(super) allow_triggered: bool,
    pub(super) condition: Condition,
}

/// What the event of the source must also do to trigger the skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Condition {
    /// Nothing.
    None,
    /// Kill the enemy, which the breakdown assumes of each event (`assumingEveryHitKills`).
    Kill,
}

/// A trigger on any hit of the player.
const ON_HIT: TriggerConfig = TriggerConfig {
    best: Best::Fastest,
    kind: SourceKind::Any,
    event: Event::Hit,
    chance: Chance::Always,
    overlaps: false,
    from_support: false,
    allow_triggered: true,
    condition: Condition::None,
};

/// A trigger on any critical hit of the player. Some skills set `triggerOnCrit` with a stat, and
/// others with the passive skill that grants the trigger.
const ON_CRIT: TriggerConfig = TriggerConfig {
    best: Best::Critical,
    event: Event::CriticalHit,
    ..ON_HIT
};

/// A trigger on the use of a supported skill.
const ON_SUPPORTED_USE: TriggerConfig = TriggerConfig {
    event: Event::Use,
    from_support: true,
    ..ON_HIT
};

/// A trigger on a hit of a supported skill, with a chance from modifiers.
const ON_SUPPORTED_HIT: TriggerConfig = TriggerConfig {
    from_support: true,
    chance: Chance::Modifiers,
    ..ON_HIT
};

/// Trigger of a skill by its id (`configTable`).
pub(in crate::calc::offense::triggers) fn config(skill_id: &str) -> Option<TriggerConfig> {
    Some(match skill_id {
        "ElementalExpressionTriggeredPlayer" => TriggerConfig {
            kind: SourceKind::MeleeAttack,
            chance: Chance::Attribute,
            ..ON_CRIT
        },
        "ElementalStormPlayer" => TriggerConfig {
            best: Best::ElementalCritical,
            kind: SourceKind::Spell,
            overlaps: true,
            ..ON_CRIT
        },
        "HollowResonancePlayer" | "UniqueBreachLightningBoltPlayer" => ON_CRIT,
        "RainOfBladesTriggeredPlayer" => TriggerConfig {
            kind: SourceKind::ProjectileAttack,
            ..ON_HIT
        },
        "UniqueDuskVigilTriggeredBlazingClusterPlayer" => TriggerConfig {
            kind: SourceKind::Spell,
            event: Event::Use,
            ..ON_HIT
        },
        "UniqueEarthboundTriggeredSparkPlayer" => TriggerConfig {
            chance: Chance::Modifiers,
            condition: Condition::Kill,
            ..ON_HIT
        },
        "TriggeredManaFlarePlayer" => TriggerConfig {
            best: Best::Critical,
            kind: SourceKind::Spell,
            from_support: true,
            allow_triggered: false,
            ..ON_HIT
        },
        "TriggeredManaFlareAttackPlayer" => TriggerConfig {
            best: Best::Critical,
            kind: SourceKind::Attack,
            from_support: true,
            allow_triggered: false,
            ..ON_HIT
        },
        "TriggeredBloodNovaPlayer" => TriggerConfig {
            kind: SourceKind::Attack,
            from_support: true,
            ..ON_HIT
        },
        "DoomBlastPlayerTwo" => TriggerConfig {
            event: Event::CurseRemoved,
            allow_triggered: false,
            ..ON_SUPPORTED_USE
        },
        "ChaosFrogExplosionPlayer" => TriggerConfig {
            event: Event::FrogSpawn,
            allow_triggered: false,
            ..ON_SUPPORTED_USE
        },
        "DoomBlastPlayer" => TriggerConfig {
            allow_triggered: false,
            condition: Condition::Kill,
            ..ON_SUPPORTED_USE
        },
        "TriggeredDecayingHexPlayer"
        | "TriggeredCorruptingCryPlayer"
        | "TriggeredCorruptingCryTwoPlayer"
        | "TriggeredCorruptingCryThreePlayer"
        | "TriggeredBrambleslamPlayer"
        | "TriggeredCraterPlayer" => ON_SUPPORTED_USE,
        "TriggeredVolcanicEruptionPlayer" => TriggerConfig {
            allow_triggered: false,
            ..ON_SUPPORTED_HIT
        },
        "TriggeredFieryDeathPlayer"
        | "TriggeredLightningDetonateDeadPlayer"
        | "TriggeredSupportFrozenSpiteIceFragmentPlayer"
        | "TriggeredBoneShrapnelPlayer" => TriggerConfig {
            condition: Condition::Kill,
            ..ON_SUPPORTED_HIT
        },
        "TriggeredFanTheFlamesPlayer" | "TriggeredFanTheFlamesPlayerTwo" => TriggerConfig {
            kind: SourceKind::Attack,
            ..ON_SUPPORTED_HIT
        },
        "TriggeredFanTheFlamesSpellPlayer" | "TriggeredFanTheFlamesSpellPlayerTwo" => {
            TriggerConfig {
                kind: SourceKind::Spell,
                ..ON_SUPPORTED_HIT
            }
        }
        _ => return None,
    })
}
