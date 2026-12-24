//! The game art of the options that name a thing of the game, such as a charge or an ailment: a
//! passive icon of the tree art. An option keeps its line icon when the art would not explain it or
//! is not clear at the size of a tile.

use pob_core::Game;

use super::pattern::first_match;

/// The icons of a thing in the tree art of each game, as paths below [`FOLDER`] without the
/// extension. `None` when no icon of the game shows the thing.
#[derive(Clone, Copy)]
struct Art {
    poe1: Option<&'static str>,
    poe2: Option<&'static str>,
}

const FOLDER: &str = "Art/2DArt/SkillIcons/passives/";

const LINE_ICON: Art = Art {
    poe1: None,
    poe2: None,
};

const fn same(name: &'static str) -> Art {
    each(name, name)
}

const fn each(poe1: &'static str, poe2: &'static str) -> Art {
    Art {
        poe1: Some(poe1),
        poe2: Some(poe2),
    }
}

const fn poe1(name: &'static str) -> Art {
    Art {
        poe1: Some(name),
        poe2: None,
    }
}

const fn poe2(name: &'static str) -> Art {
    Art {
        poe1: None,
        poe2: Some(name),
    }
}

/// The art of the options with these names. The first match counts.
const ART: &[(Art, &[&str])] = &[
    // A ground and an area would look the same as the ailment that they give. The settings of the
    // calculation, the enemy, and the map are no things of the game.
    (
        LINE_ICON,
        &[
            "*Ground",
            "*Area",
            "*Mode",
            "*Shrine*",
            "playerCursedWith*",
            "MapPrefix*",
            "MapSuffix*",
            "multiplierMapMod*",
        ],
    ),
    // Charges and buffs.
    (same("chargeint"), &["*PowerCharge*"]),
    (same("chargedex"), &["*FrenzyCharge*"]),
    (same("chargestr"), &["*EnduranceCharge*"]),
    (same("Rage"), &["*Rage", "sacrificedRageCount"]),
    (same("newnewattackspeed"), &["*Onslaught"]),
    (poe1("FortifyNode"), &["*Fortification"]),
    (poe1("Assassin/Elusive"), &["*Elusive"]),
    (
        each("Hierophant/ArcaneSurge", "Stormweaver/GrantsArcaneSurge"),
        &["*ArcaneSurge"],
    ),
    (
        each("DeadEye/GatherWinds", "DeadEye/DeadeyeTailwind"),
        &["*Tailwind"],
    ),
    (poe2("Lich/LichUnholyMight"), &["*UnholyMight"]),
    (poe1("EvasionAndPhasingNotable"), &["*Phasing"]),
    (poe2("Knight/KnightBlockGuardBuff"), &["guardAmount"]),
    (
        poe2("MartialArtist/MartialArtistAllAttacksGenerateCombo"),
        &["multiplierCombo"],
    ),
    (poe1("Warden/WardenBarkskin1"), &["barkskinStacks"]),
    // Ailments and debuffs.
    (same("elementaldamage"), &["*FreezeShockIgnite*"]),
    (
        each(
            "Elementalist/ShockSpecialisation",
            "Stormweaver/ShockAddditionalTime",
        ),
        &["*Shock*"],
    ),
    (
        each(
            "Elementalist/ChillSpecialisation",
            "Stormweaver/ChillAddditionalTime",
        ),
        &["*Chill*"],
    ),
    (same("frostborn"), &["*Frozen*", "*Freeze*"]),
    (
        each("Elementalist/IgniteSpecialisation", "Infernalist/Fireblood"),
        &["*Ignite*"],
    ),
    (poe2("firedamagestr"), &["*Burning"]),
    (poe1("hellfire"), &["*Scorched*", "ScorchStacks"]),
    (same("Poison"), &["*Poison*"]),
    (each("BleedingNotable1", "FasterBleeding2"), &["*Bleed*"]),
    (
        each("ImpaleNotable1", "DexterityImpaleNode1"),
        &["*Impale*"],
    ),
    (
        each("Occultist/WitheringPresence", "WitheringDisintegration"),
        &["*Withered*"],
    ),
    (poe1("Saboteur/ShadowsDarknessBlind"), &["*Blinded"]),
    (same("stunstr"), &["*Stun*"]),
    (poe2("DexterityDazeNode"), &["*Dazed"]),
    (
        poe2("Tactician/TacticianPinnedEnemiesCannotAct"),
        &["*Pinned*"],
    ),
    (
        poe2("ArmourBreak1BuffIcon"),
        &["*ArmourBroken", "*ArmourBreak"],
    ),
    (poe2("Titan/TitanYourHitsCrushEnemies"), &["*Crushed"]),
    (
        poe1("Guardian/GuardianHallowingFlameNode"),
        &["*HallowingFlame*"],
    ),
    (same("CurseEffectNode"), &["*Curse*", "balanceOfTerror*"]),
    (each("Mark", "MarkNode"), &["conditionCastMark*"]),
    // Skills and what they place.
    (
        each("WarcryBuffEffectNotable", "WarCryEffect"),
        &["*Warcry*"],
    ),
    (
        each("BannerAreaNode", "Knight/KnightBannerBase"),
        &["banner*"],
    ),
    (same("totemandbranddamage"), &["*Totem*"]),
    (poe1("Brand1"), &["*Brand*"]),
    (same("Trap"), &["*Trap*", "trapsPerThrow"]),
    (
        poe1("MineTrap"),
        &["*Mines*", "*MineDetonated*", "minesPerThrow"],
    ),
    (poe2("GrenadeNode"), &["*Grenade*"]),
    (poe1("clustersLink2"), &["*Link*"]),
    (same("flaskint"), &["*ManaFlask*", "*SapphireFlask*"]),
    (same("flaskstr"), &["*Flask*"]),
    (poe2("CharmNode1"), &["*Charm*"]),
    (same("blockstr"), &["*Blocked*"]),
    (poe2("SwordparryNode"), &["*Parr*"]),
    (poe2("DruidGenericShapeshiftNode"), &["*Shapeshift*"]),
    (poe2("BuriedBladesNode"), &["*BuriedBlades*"]),
    (poe2("InstillationsNode1"), &["*InfusionConsumed*"]),
    (
        poe2("CrossbowNode"),
        &["*Reloaded*", "multiplierDifferentAmmoFired"],
    ),
    (
        each("MovementSpeedandEvasionPassive", "MovementSpeedandEvasion"),
        &["*Moving", "*Sprinting"],
    ),
    (
        same("lifeleech"),
        &["conditionLeeching", "conditionLeechingLife"],
    ),
    (poe1("GolemsNode"), &["*Golem*"]),
    (poe2("CompanionsNode1"), &["*Companion*", "companion*"]),
    (same("miniondamageBlue"), &["*Minion*", "minion*"]),
];

/// The art of the option `name` in `game`, by its name in [`sprite_key`].
pub(in crate::tabs::config) fn art_of(game: Game, name: &str) -> Option<&'static str> {
    first_match(ART, name)?.of(game)
}

/// The names of the art of all options of `game`. A name can repeat.
pub(in crate::tabs::config) fn art_names(game: Game) -> impl Iterator<Item = &'static str> {
    ART.iter().filter_map(move |(art, _)| art.of(game))
}

/// The key of the sprite `name` in the tree art of `game`.
pub(in crate::tabs::config) fn sprite_key(game: Game, name: &str) -> String {
    let extension = match game {
        Game::Poe1 => "png",
        Game::Poe2 => "dds",
    };
    format!("{FOLDER}{name}.{extension}")
}

impl Art {
    const fn of(self, game: Game) -> Option<&'static str> {
        match game {
            Game::Poe1 => self.poe1,
            Game::Poe2 => self.poe2,
        }
    }
}
