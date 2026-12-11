//! Phrases that scale by a multiplier.

use crate::mod_parser::part::{Wrap, part};
use crate::mod_parser::tag::{
    TagFields, cond, enemy_cond, global_limit, mult, mult_at_least, mults,
};
use crate::mod_parser::text::title;

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static MULTIPLIERS: &[PartEntry] = &[
    ("on enemies", |_| part()),
    ("while active", |_| part()),
    ("for (%d+) seconds", |_| part()),
    ("when you hit a unique enemy", |_| {
        part().tag(enemy_cond("RareOrUnique"))
    }),
    (" on critical strike", |_| {
        part().tag(cond("CriticalStrike"))
    }),
    ("from critical strikes", |_| {
        part().tag(cond("CriticalStrike"))
    }),
    ("with critical strikes", |_| {
        part().tag(cond("CriticalStrike"))
    }),
    ("by enemies killed with a critical strike", |_| {
        part().tag(cond("CritRecently")).tag(cond("KilledRecently"))
    }),
    ("while affected by auras you cast", |_| {
        part().tag(cond("AffectedByAura"))
    }),
    ("for you and nearby allies", |_| part().wrap(Wrap::Aura)),
    ("to you and allies", |_| part().wrap(Wrap::Aura)),
    // Multipliers
    ("per power charge", |_| part().tag(mult("PowerCharge"))),
    ("per frenzy charge", |_| part().tag(mult("FrenzyCharge"))),
    ("per endurance charge", |_| {
        part().tag(mult("EnduranceCharge"))
    }),
    ("per brine charge", |_| part().tag(mult("BrineCharge"))),
    ("per siphoning charge", |_| {
        part().tag(mult("SiphoningCharge"))
    }),
    ("per spirit charge", |_| part().tag(mult("SpiritCharge"))),
    ("per challenger charge", |_| {
        part().tag(mult("ChallengerCharge"))
    }),
    ("per maximum power charge", |_| {
        part().tag(mult("PowerChargeMax"))
    }),
    ("per gale force", |_| part().tag(mult("GaleForce"))),
    ("per intensity", |_| part().tag(mult("Intensity"))),
    ("per brand", |_| part().tag(mult("ActiveBrand"))),
    ("per brand, up to a maximum of (%d+)%%", |c| {
        part().tag([mult("ActiveBrand"), global_limit(c.num(1), "ChipAway")])
    }),
    ("per blitz charge", |_| part().tag(mult("BlitzCharge"))),
    ("per ghost shroud", |_| part().tag(mult("GhostShroud"))),
    ("per crab barrier", |_| part().tag(mult("CrabBarrier"))),
    ("per rage", |_| part().tag(mult("Rage"))),
    ("per rage while you are not losing rage", |_| {
        part().tag(mult("Rage"))
    }),
    ("per (%d+) rage", |c| part().tag(mult("Rage").div(c.num(1)))),
    ("per mana burn", |_| part().tag(mult("ManaBurnStacks"))),
    ("per mana burn on you", |_| {
        part().tag(mult("ManaBurnStacks"))
    }),
    ("per mana burn, up to a maximum of (%d+)%%", |c| {
        part().tag(mult("ManaBurnStacks").limit(c.num(1)).limit_total())
    }),
    ("per level", |_| part().tag(mult("Level"))),
    ("per (%d+) player levels", |c| {
        part().tag(mult("Level").div(c.num(1)))
    }),
    ("per defiance", |_| part().tag(mult("Defiance"))),
    ("per (%d+)%% (%a+) effect on enemy", |c| {
        part().tag(
            mult(&format!("{}Effect", title(c.text(2))))
                .actor("enemy")
                .div(c.num(1)),
        )
    }),
    ("for each equipped normal item", |_| {
        part().tag(mult("NormalItem"))
    }),
    ("for each normal item equipped", |_| {
        part().tag(mult("NormalItem"))
    }),
    ("for each normal item you have equipped", |_| {
        part().tag(mult("NormalItem"))
    }),
    ("for each equipped magic item", |_| {
        part().tag(mult("MagicItem"))
    }),
    ("for each magic item equipped", |_| {
        part().tag(mult("MagicItem"))
    }),
    ("for each magic item you have equipped", |_| {
        part().tag(mult("MagicItem"))
    }),
    ("for each equipped rare item", |_| {
        part().tag(mult("RareItem"))
    }),
    ("for each rare item equipped", |_| {
        part().tag(mult("RareItem"))
    }),
    ("for each rare item you have equipped", |_| {
        part().tag(mult("RareItem"))
    }),
    ("for each equipped unique item", |_| {
        part().tag(mult("UniqueItem"))
    }),
    ("for each unique item equipped", |_| {
        part().tag(mult("UniqueItem"))
    }),
    ("for each unique item you have equipped", |_| {
        part().tag(mult("UniqueItem"))
    }),
    ("per elder item equipped", |_| part().tag(mult("ElderItem"))),
    ("per shaper item equipped", |_| {
        part().tag(mult("ShaperItem"))
    }),
    ("per elder or shaper item equipped", |_| {
        part().tag(mult("ShaperOrElderItem"))
    }),
    ("if (%d+) (%a+) items are equipped", |c| {
        part().tag(mult_at_least(
            &format!("{}Item", title(c.text(2))),
            c.num(1),
        ))
    }),
    ("for each corrupted item equipped", |_| {
        part().tag(mult("CorruptedItem"))
    }),
    ("for each equipped corrupted item", |_| {
        part().tag(mult("CorruptedItem"))
    }),
    ("for each uncorrupted item equipped", |_| {
        part().tag(mult("NonCorruptedItem"))
    }),
    ("per equipped claw", |_| part().tag(mult("ClawItem"))),
    ("per equipped dagger", |_| part().tag(mult("DaggerItem"))),
    ("per equipped axe", |_| part().tag(mult("AxeItem"))),
    ("per equipped ring", |_| part().tag(mult("RingItem"))),
    ("per equipped flask", |_| part().tag(mult("FlaskItem"))),
    ("per equipped sword", |_| part().tag(mult("SwordItem"))),
    ("per equipped jewel", |_| part().tag(mult("JewelItem"))),
    ("per equipped mace", |_| part().tag(mult("MaceItem"))),
    ("per equipped sceptre", |_| part().tag(mult("SceptreItem"))),
    ("per equipped wand", |_| part().tag(mult("WandItem"))),
    ("per claw", |_| part().tag(mult("ClawItem"))),
    ("per dagger", |_| part().tag(mult("DaggerItem"))),
    ("per axe", |_| part().tag(mult("AxeItem"))),
    ("per ring", |_| part().tag(mult("RingItem"))),
    ("per flask", |_| part().tag(mult("FlaskItem"))),
    ("per sword", |_| part().tag(mult("SwordItem"))),
    ("per jewel", |_| part().tag(mult("JewelItem"))),
    ("per mace", |_| part().tag(mult("MaceItem"))),
    ("per sceptre", |_| part().tag(mult("SceptreItem"))),
    ("per wand", |_| part().tag(mult("WandItem"))),
    ("per abyssa?l? jewel affecting you", |_| {
        part().tag(mult("AbyssJewel"))
    }),
    ("for each herald b?u?f?f?s?k?i?l?l? ?affecting you", |_| {
        part().tag(mult("Herald"))
    }),
    (
        "for each of your aura or herald skills affecting you",
        |_| part().tag(mults(&["Herald", "AuraAffectingSelf"])),
    ),
    ("for each type of abyssa?l? jewel affecting you", |_| {
        part().tag(mult("AbyssJewelType"))
    }),
    (
        "per (.+) eye jewel affecting you, up to a maximum of %+?(%d+)%%",
        |c| {
            part().tag(
                mult(&format!("{}EyeJewel", title(c.text(1))))
                    .limit(c.num(2))
                    .limit_total(),
            )
        },
    ),
    ("per sextant affecting the area", |_| {
        part().tag(mult("Sextant"))
    }),
    ("per buff on you", |_| part().tag(mult("BuffOnSelf"))),
    ("per hit suppressed recently", |_| {
        part().tag(mult("HitsSuppressedRecently"))
    }),
    ("per curse on enemy", |_| part().tag(mult("CurseOnEnemy"))),
    ("for each curse on enemy", |_| {
        part().tag(mult("CurseOnEnemy"))
    }),
    ("for each curse on the enemy", |_| {
        part().tag(mult("CurseOnEnemy"))
    }),
    ("per curse on you", |_| part().tag(mult("CurseOnSelf"))),
    ("per poison on you", |_| part().tag(mult("PoisonStack"))),
    ("for each poison on you", |_| {
        part().tag(mult("PoisonStack"))
    }),
    ("for each poison on you up to a maximum of (%d+)%%", |c| {
        part().tag(mult("PoisonStack").limit(c.num(1)).limit_total())
    }),
    ("per poison on you, up to (%d+) per second", |c| {
        part().tag(mult("PoisonStack").limit(c.num(1)).limit_total())
    }),
    ("for each poison you have inflicted recently", |_| {
        part().tag(mult("PoisonAppliedRecently"))
    }),
    ("per withered debuff on enemy", |_| {
        part().tag(mult("WitheredStack").actor("enemy").limit(15.0))
    }),
    (
        "for each poison you have inflicted recently, up to a maximum of (%d+)%%",
        |c| {
            part().tag([
                mult("PoisonAppliedRecently"),
                global_limit(c.num(1), "DurationPerPoisonRecently"),
            ])
        },
    ),
    (
        "for each time you have shocked a non%-shocked enemy recently, up to a maximum of (%d+)%%",
        |c| {
            part().tag(
                mult("ShockedNonShockedEnemyRecently")
                    .limit(c.num(1))
                    .limit_total(),
            )
        },
    ),
    ("for each shocked enemy you've killed recently", |_| {
        part().tag(mult("ShockedEnemyKilledRecently"))
    }),
    ("per enemy killed recently, up to (%d+)%%", |c| {
        part().tag(mult("EnemyKilledRecently").limit(c.num(1)).limit_total())
    }),
    ("per (%d+) rampage kills", |c| {
        part().tag(
            mult("Rampage")
                .div(c.num(1))
                .limit(1000.0 / c.num(1))
                .limit_total(),
        )
    }),
    ("per minion, up to ?a? ?m?a?x?i?m?u?m? ?o?f? (%d+)%%", |c| {
        part().tag(mult("SummonedMinion").limit(c.num(1)).limit_total())
    }),
    ("per minion from your non%-vaal skills", |_| {
        part().tag(mult("NonVaalSummonedMinion"))
    }),
    ("per minion", |_| part().tag(mult("SummonedMinion"))),
    (
        "for each enemy you or your minions have killed recently, up to (%d+)%%",
        |c| {
            part().tag(
                mults(&["EnemyKilledRecently", "EnemyKilledByMinionsRecently"])
                    .limit(c.num(1))
                    .limit_total(),
            )
        },
    ),
    (
        "for each enemy you or your minions have killed recently, up to (%d+)%% per second",
        |c| {
            part().tag(
                mults(&["EnemyKilledRecently", "EnemyKilledByMinionsRecently"])
                    .limit(c.num(1))
                    .limit_total(),
            )
        },
    ),
    (
        "for each (%d+) total mana y?o?u? ?h?a?v?e? ?spent recently",
        |c| part().tag(mult("ManaSpentRecently").div(c.num(1))),
    ),
    (
        "for each (%d+) total mana you have spent recently, up to (%d+)%%",
        |c| {
            part().tag(
                mult("ManaSpentRecently")
                    .div(c.num(1))
                    .limit(c.num(2))
                    .limit_total(),
            )
        },
    ),
    ("per (%d+) mana spent recently, up to (%d+)%%", |c| {
        part().tag(
            mult("ManaSpentRecently")
                .div(c.num(1))
                .limit(c.num(2))
                .limit_total(),
        )
    }),
    (
        "for each time you've blocked in the past 10 seconds",
        |_| part().tag(mult("BlockedPast10Sec")),
    ),
    ("per enemy killed by you or your totems recently", |_| {
        part().tag(mults(&[
            "EnemyKilledRecently",
            "EnemyKilledByTotemsRecently",
        ]))
    }),
    ("per nearby enemy, up to %+?(%d+)%%", |c| {
        part().tag(mult("NearbyEnemies").limit(c.num(1)).limit_total())
    }),
    ("per enemy in close range", |_| {
        part().tag(cond("AtCloseRange")).tag(mult("NearbyEnemies"))
    }),
    ("per red socket", |_| {
        part().tag(mult("RedSocketIn{SlotName}"))
    }),
    ("per green socket on main hand weapon", |_| {
        part().tag(mult("GreenSocketInWeapon 1"))
    }),
    ("per green socket on", |_| {
        part().tag(mult("GreenSocketInWeapon 1"))
    }),
    ("per red socket on main hand weapon", |_| {
        part().tag(mult("RedSocketInWeapon 1"))
    }),
    ("per red socket on equipped staff", |_| {
        part()
            .tag(mult("RedSocketInWeapon 1"))
            .tag(cond("UsingStaff"))
    }),
    ("per blue socket on equipped staff", |_| {
        part()
            .tag(mult("BlueSocketInWeapon 1"))
            .tag(cond("UsingStaff"))
    }),
    ("per green socket", |_| {
        part().tag(mult("GreenSocketIn{SlotName}"))
    }),
    ("per blue socket", |_| {
        part().tag(mult("BlueSocketIn{SlotName}"))
    }),
    ("per white socket", |_| {
        part().tag(mult("WhiteSocketIn{SlotName}"))
    }),
    (
        "for each unlinked socket in equipped two handed weapon",
        |_| {
            part()
                .tag(mult("UnlinkedSocketInWeapon 1"))
                .tag(cond("UsingTwoHandedWeapon"))
        },
    ),
    ("for each empty red socket on any equipped item", |_| {
        part().tag(mult("EmptyRedSocketsInAnySlot"))
    }),
    ("for each empty green socket on any equipped item", |_| {
        part().tag(mult("EmptyGreenSocketsInAnySlot"))
    }),
    ("for each empty blue socket on any equipped item", |_| {
        part().tag(mult("EmptyBlueSocketsInAnySlot"))
    }),
    ("for each empty white socket on any equipped item", |_| {
        part().tag(mult("EmptyWhiteSocketsInAnySlot"))
    }),
    ("per socketed gem", |_| {
        part().tag(mult("SocketedGemsIn{SlotName}"))
    }),
    ("per socketed red gem", |_| {
        part().tag(mult("SocketedRedGemsIn{SlotName}"))
    }),
    ("per socketed green gem", |_| {
        part().tag(mult("SocketedGreenGemsIn{SlotName}"))
    }),
    ("per socketed blue gem", |_| {
        part().tag(mult("SocketedBlueGemsIn{SlotName}"))
    }),
    ("per socketed murderous eye jewel", |_| {
        part().tag(mult("MurderousEyeJewelIn{SlotName}"))
    }),
    ("per socketed searching eye jewel", |_| {
        part().tag(mult("SearchingEyeJewelIn{SlotName}"))
    }),
    ("per socketed hypnotic eye jewel", |_| {
        part().tag(mult("HypnoticEyeJewelIn{SlotName}"))
    }),
    ("per socketed ghastly eye jewel", |_| {
        part().tag(mult("GhastlyEyeJewelIn{SlotName}"))
    }),
    ("for each impale on enemy", |_| {
        part().tag(mult("ImpaleStacks").actor("enemy"))
    }),
    ("per impale on enemy", |_| {
        part().tag(mult("ImpaleStacks").actor("enemy"))
    }),
    ("per grasping vine", |_| {
        part().tag(mult("GraspingVinesCount"))
    }),
    ("per fragile regrowth", |_| {
        part().tag(mult("FragileRegrowthCount"))
    }),
    ("per bark", |_| part().tag(mult("BarkskinStacks"))),
    ("per bark below maximum", |_| {
        part().tag(mult("MissingBarkskinStacks"))
    }),
    ("per allocated mastery passive skill", |_| {
        part().tag(mult("AllocatedMastery"))
    }),
    ("per allocated notable passive skill", |_| {
        part().tag(mult("AllocatedNotable"))
    }),
    (
        "for each different type of mastery you have allocated",
        |_| part().tag(mult("AllocatedMasteryType")),
    ),
    ("per grand spectrum", |_| part().tag(mult("GrandSpectrum"))),
    (
        "per second you've been stationary, up to a maximum of (%d+)%%",
        |c| part().tag(mult("StationarySeconds").limit(c.num(1)).limit_total()),
    ),
    ("per elemental ailment you've inflicted recently", |_| {
        part().tag(mult("AppliedAilmentsRecently"))
    }),
];
