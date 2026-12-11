//! Phrases that depend on the enemy.

use pob_core::mod_db::KeywordFlags as KF;

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{
    TagFields, any_enemy_cond, cond, enemy_cond, mult, mult_at_least, no_enemy_cond, not_cond,
    not_enemy_cond,
};
use crate::mod_parser::text::title;

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static ENEMY: &[PartEntry] = &[
    // Enemy status conditions
    ("at close range", |_| part().tag(cond("AtCloseRange"))),
    ("not at close range", |_| {
        part().tag(not_cond("AtCloseRange"))
    }),
    ("against rare and unique enemies", |_| {
        part().tag(enemy_cond("RareOrUnique"))
    }),
    ("by s?l?a?i?n? rare [ao][nr]d? unique enemies", |_| {
        part().tag(enemy_cond("RareOrUnique"))
    }),
    ("against unique enemies", |_| {
        part().tag(enemy_cond("RareOrUnique"))
    }),
    ("against enemies on full life", |_| {
        part().tag(enemy_cond("FullLife"))
    }),
    ("against enemies that are on full life", |_| {
        part().tag(enemy_cond("FullLife"))
    }),
    ("against enemies on low life", |_| {
        part().tag(enemy_cond("LowLife"))
    }),
    ("against enemies that are on low life", |_| {
        part().tag(enemy_cond("LowLife"))
    }),
    ("against enemies that are not on low life", |_| {
        part().tag(not_enemy_cond("LowLife"))
    }),
    ("to enemies which have energy shield", |_| {
        part()
            .keywords(KF::HIT | KF::AILMENT)
            .tag(enemy_cond("HaveEnergyShield"))
    }),
    ("against cursed enemies", |_| {
        part().tag(enemy_cond("Cursed"))
    }),
    ("against stunned enemies", |_| {
        part().tag(enemy_cond("Stunned"))
    }),
    ("on cursed enemies", |_| part().tag(enemy_cond("Cursed"))),
    ("of cursed enemies'", |_| part().tag(enemy_cond("Cursed"))),
    ("when hitting cursed enemies", |_| {
        part().keywords(KF::HIT).tag(enemy_cond("Cursed"))
    }),
    ("from cursed enemies", |_| part().tag(enemy_cond("Cursed"))),
    ("against marked enemy", |_| part().tag(enemy_cond("Marked"))),
    ("when hitting marked enemy", |_| {
        part().keywords(KF::HIT).tag(enemy_cond("Marked"))
    }),
    ("from marked enemy", |_| part().tag(enemy_cond("Marked"))),
    ("against taunted enemies", |_| {
        part().tag(enemy_cond("Taunted"))
    }),
    ("against bleeding enemies", |_| {
        part().tag(enemy_cond("Bleeding"))
    }),
    ("you inflict on bleeding enemies", |_| {
        part().tag(enemy_cond("Bleeding"))
    }),
    ("to bleeding enemies", |_| {
        part().tag(enemy_cond("Bleeding"))
    }),
    ("from bleeding enemies", |_| {
        part().tag(enemy_cond("Bleeding"))
    }),
    ("against poisoned enemies", |_| {
        part().tag(enemy_cond("Poisoned"))
    }),
    ("you inflict on poisoned enemies", |_| {
        part().tag(enemy_cond("Poisoned"))
    }),
    ("to poisoned enemies", |_| {
        part().tag(enemy_cond("Poisoned"))
    }),
    ("against enemies affected by (%d+) or more poisons", |c| {
        part().tag(mult_at_least("PoisonStack", c.num(1)).actor("enemy"))
    }),
    ("against enemies affected by at least (%d+) poisons", |c| {
        part().tag(mult_at_least("PoisonStack", c.num(1)).actor("enemy"))
    }),
    ("against hindered enemies", |_| {
        part().tag(enemy_cond("Hindered"))
    }),
    ("against maimed enemies", |_| {
        part().tag(enemy_cond("Maimed"))
    }),
    ("you inflict on maimed enemies", |_| {
        part().tag(enemy_cond("Maimed"))
    }),
    ("against blinded enemies", |_| {
        part().tag(enemy_cond("Blinded"))
    }),
    ("against excommunicated enemies", |_| {
        part().tag(enemy_cond("Excommunicated"))
    }),
    ("from blinded enemies", |_| {
        part().tag(enemy_cond("Blinded"))
    }),
    ("against burning enemies", |_| {
        part().tag(enemy_cond("Burning"))
    }),
    ("against ignited enemies", |_| {
        part().tag(enemy_cond("Ignited"))
    }),
    ("to ignited enemies", |_| part().tag(enemy_cond("Ignited"))),
    ("against shocked enemies", |_| {
        part().tag(enemy_cond("Shocked"))
    }),
    ("you inflict on shocked enemies", |_| {
        part().tag(enemy_cond("Shocked"))
    }),
    ("to shocked enemies", |_| part().tag(enemy_cond("Shocked"))),
    ("inflicted on shocked enemies", |_| {
        part().tag(enemy_cond("Shocked"))
    }),
    ("enemies which are shocked", |_| {
        part().tag(enemy_cond("Shocked"))
    }),
    ("against frozen enemies", |_| {
        part().tag(enemy_cond("Frozen"))
    }),
    ("to frozen enemies", |_| part().tag(enemy_cond("Frozen"))),
    ("against chilled enemies", |_| {
        part().tag(enemy_cond("Chilled"))
    }),
    ("you inflict on chilled enemies", |_| {
        part().tag(enemy_cond("Chilled"))
    }),
    ("to chilled enemies", |_| part().tag(enemy_cond("Chilled"))),
    ("inflicted on chilled enemies", |_| {
        part().tag(enemy_cond("Chilled"))
    }),
    ("enemies which are chilled", |_| {
        part().tag(enemy_cond("Chilled"))
    }),
    ("against chilled or frozen enemies", |_| {
        part().tag(any_enemy_cond(&["Chilled", "Frozen"]))
    }),
    ("against frozen, shocked or ignited enemies", |_| {
        part().tag(any_enemy_cond(&["Frozen", "Shocked", "Ignited"]))
    }),
    ("against enemies affected by elemental ailments", |_| {
        part().tag(any_enemy_cond(&[
            "Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped",
        ]))
    }),
    ("against enemies affected by ailments", |_| {
        part().tag(any_enemy_cond(&[
            "Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped", "Poisoned",
            "Bleeding",
        ]))
    }),
    (
        "against enemies that are affected by elemental ailments",
        |_| {
            part().tag(any_enemy_cond(&[
                "Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped",
            ]))
        },
    ),
    (
        "against enemies that are affected by no elemental ailments",
        |_| {
            part()
                .tag(no_enemy_cond(&[
                    "Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped",
                ]))
                .tag(cond("Effective"))
        },
    ),
    ("against enemies affected by (%d+) spider's webs", |c| {
        part().tag(mult_at_least("Spider's WebStack", c.num(1)).actor("enemy"))
    }),
    ("against enemies on consecrated ground", |_| {
        part().tag(enemy_cond("OnConsecratedGround"))
    }),
    (
        "against enemies with a higher percentage of their life remaining than you",
        |_| part().tag(enemy_cond("HigherLifePercentThanPlayer")),
    ),
    ("if (%d+)%% of curse duration expired", |c| {
        part().tag(mult_at_least("CurseExpired", c.num(1)).actor("enemy"))
    }),
    ("against enemies with (%w+) exposure", |c| {
        part().tag(enemy_cond(&format!("Has{}Exposure", title(c.text(1)))))
    }),
    ("by s?l?a?i?n? ?frozen enemies", |_| {
        part().tag(enemy_cond("Frozen"))
    }),
    ("by s?l?a?i?n? ?shocked enemies", |_| {
        part().tag(enemy_cond("Shocked"))
    }),
    // Enemy multipliers
    ("per freeze, shock [ao][nr]d? ignite on enemy", |_| {
        part().tag(mult("FreezeShockIgniteOnEnemy"))
    }),
    ("per poison affecting enemy", |_| {
        part().tag(mult("PoisonStack").actor("enemy"))
    }),
    ("per poison affecting enemy, up to %+([%d%.]+)%%", |c| {
        part().tag(
            mult("PoisonStack")
                .actor("enemy")
                .limit(c.num(1))
                .limit_total(),
        )
    }),
    ("for each spider's web on the enemy", |_| {
        part().tag(mult("Spider's WebStack").actor("enemy"))
    }),
];
