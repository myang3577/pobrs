//! The icon of each option.

use rubigo::IconName;

use super::pattern::first_match;
use super::subject_of;

/// The icon of the options with these names. The first match counts.
const ICONS: &[(IconName, &[&str])] = &[
    (
        IconName::Crown,
        &[
            "enemyIsBoss",
            "presetBossSkills",
            "configBossFaceBroken",
            "*RareOrUnique*",
            "*UniqueEnemy*",
        ],
    ),
    (IconName::Plus, &["MapPrefix*", "MapSuffix*"]),
    (IconName::Map, &["multiplierMapMod*", "multiplierSextant"]),
    (
        IconName::WandSparkles,
        &[
            "playerCursedWith*",
            "*Curse*",
            "*Hex*",
            "*Mark*",
            "balanceOfTerror*",
        ],
    ),
    (IconName::Star, &["pantheon*", "*Shrine*"]),
    (IconName::Users, &["bandit"]),
    (IconName::Gem, &["overrideEmpty*", "ignoreJewelLimits"]),
    (IconName::Shirt, &["ignoreItemDisablers"]),
    (
        IconName::Ruler,
        &["*Distance", "*CloseRange", "*Radius", "*SizePreset"],
    ),
    (
        IconName::Hourglass,
        &[
            "cooldownMode",
            "conditionStationary",
            "*Seconds",
            "*Duration*",
            "*Channelling*",
        ],
    ),
    (IconName::Heart, &["lifeRegenMode"]),
    (
        IconName::Shield,
        &[
            "EHPUnluckyWorstOf",
            "DisableEHPGainOnBlock",
            "armourCalculationMode",
            "resistancePenalty",
            "*MaxResist",
        ],
    ),
    (
        IconName::FlaskConical,
        &["ailmentMode", "*Flask*", "*Tincture*", "*Charm*"],
    ),
    (
        IconName::Sparkles,
        &["*Charge*", "overrideSpiritInfusion", "*Divinity*"],
    ),
    (
        IconName::Ghost,
        &[
            "*GhostShrouds",
            "*Spectre*",
            "*Phasing*",
            "*Elusive*",
            "*Stealth*",
        ],
    ),
    (
        IconName::Megaphone,
        &["*Warcry*", "*Taunt*", "warcryMode", "*banner*"],
    ),
    (
        IconName::Bomb,
        &["*Mine*", "*Trap*", "*Hazard*", "*Grenade*"],
    ),
    (IconName::Footprints, &["*Ground"]),
    (IconName::EyeOff, &["*Blind*"]),
    (
        IconName::Skull,
        &[
            "*Corpse*",
            "*Poison*",
            "*Wither*",
            "*Chaos*",
            "*UnholyMight",
            "*Corros*",
            "*Decay*",
            "*Maim*",
            "*Kill*",
            "*Died*",
            "*SoulEater",
        ],
    ),
    (
        IconName::Snowflake,
        &[
            "*Chill*",
            "*Cold*",
            "*Frozen*",
            "*Freeze*",
            "*Freezing*",
            "*Frost*",
            "*Brittle*",
            "Hoarfrost*",
        ],
    ),
    (
        IconName::Zap,
        &[
            "*Shock*",
            "*Lightning*",
            "*Sap*",
            "*Electrocut*",
            "*ArcaneSurge",
        ],
    ),
    (
        IconName::Flame,
        &[
            "*Ignit*",
            "*Burn*",
            "*Scorch*",
            "*Fire*",
            "*Flame*",
            "*InAsh",
            "*Rage*",
            "*Adrenaline",
        ],
    ),
    (
        IconName::Droplet,
        &[
            "*Bleed*",
            "*Leeching*",
            "*Rupture*",
            "*Incision*",
            "*Blood*",
        ],
    ),
    (
        IconName::Shield,
        &[
            "*EnergyShield*",
            "*Ward*",
            "*Block*",
            "*Suppress*",
            "*Fortif*",
            "*Armour*",
            "guardAmount",
            "*Guard*",
            "*PhysicalReduction",
            "*Parr*",
        ],
    ),
    (IconName::Droplets, &["*Mana*"]),
    (IconName::Heart, &["*Life*"]),
    (IconName::Crosshair, &["*Crit*", "enemyEvasion"]),
    (
        IconName::Wind,
        &[
            "*Onslaught",
            "*Tailwind",
            "*GaleForce",
            "*Moving",
            "*Sprinting",
            "*Movement*",
            "*Dash*",
            "*Dodge*",
            "*Travel*",
            "*Speed",
            "*Acceleration*",
        ],
    ),
    (IconName::Link, &["*Link*"]),
    (
        IconName::Pin,
        &[
            "*Pinned*",
            "*Immobilised",
            "*Hindered",
            "*Ensnared*",
            "*GraspingVines",
        ],
    ),
    (IconName::Star, &["*Stun*", "*Dazed"]),
    (
        IconName::Swords,
        &["*Hit*", "*Attack*", "*Impale*", "*Damage*"],
    ),
    (
        IconName::Ghost,
        &["*Minion*", "*Totem*", "*Golem*", "companion*"],
    ),
];

/// The icon of the option `name` of the upstream section `section`: the one of a rule, or else the
/// one of its subject.
pub(in crate::tabs::config) fn icon_of(section: &str, name: &str) -> IconName {
    first_match(ICONS, name).unwrap_or_else(|| subject_of(section, name).icon())
}
