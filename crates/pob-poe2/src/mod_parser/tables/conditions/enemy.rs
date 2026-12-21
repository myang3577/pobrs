//! Conditions of the enemy.

use pob_core::mod_db::KeywordFlags;

use crate::mod_parser::modifiers::capitalize;
use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, any_actor_condition, at_least, condition, enemy_condition, multiplier,
};

phrases! {
    pub(in crate::mod_parser) static ENEMY |c| {
        "at close range" => Scope::default().tag(condition("AtCloseRange")),
        "against rare [ao][nr]d? unique enemies" =>
            Scope::default().tag(enemy_condition("RareOrUnique")),
        "by s?l?a?i?n? rare [ao][nr]d? unique enemies" =>
            Scope::default().tag(enemy_condition("RareOrUnique")),
        "against unique enemies" => Scope::default().tag(enemy_condition("RareOrUnique")),
        "against enemies on full life" => Scope::default().tag(enemy_condition("FullLife")),
        "against targets in your presence" => Scope::default().tag(condition("EnemyInPresence")),
        "against enemies that are on full life" =>
            Scope::default().tag(enemy_condition("FullLife")),
        "that are on full life" => Scope::default().tag(enemy_condition("FullLife")),
        "against enemies on low life" => Scope::default().tag(enemy_condition("LowLife")),
        "against enemies that are on low life" => Scope::default().tag(enemy_condition("LowLife")),
        "to enemies which have energy shield" => Scope::default()
            .tag(enemy_condition("HaveEnergyShield"))
            .keywords(KeywordFlags::HIT | KeywordFlags::AILMENT),
        "against cursed enemies" => Scope::default().tag(enemy_condition("Cursed")),
        "against dazed enemies" => Scope::default().tag(enemy_condition("Dazed")),
        "against stunned enemies" => Scope::default().tag(enemy_condition("Stunned")),
        "against heavy stunned enemies" => Scope::default().tag(enemy_condition("HeavyStunned")),
        "against enemies with fully broken armour" =>
            Scope::default().tag(enemy_condition("ArmourFullyBroken")),
        "against enemies with exposure" => Scope::default().tag(enemy_condition("HasExposure")),
        "against pinned enemies" => Scope::default().tag(enemy_condition("Pinned")),
        "against immobilised enemies" => Scope::default().tag(enemy_condition("Immobilised")),
        "on cursed enemies" => Scope::default().tag(enemy_condition("Cursed")),
        "of cursed enemies'" => Scope::default().tag(enemy_condition("Cursed")),
        "when hitting cursed enemies" =>
            Scope::default().tag(enemy_condition("Cursed")).keywords(KeywordFlags::HIT),
        "from cursed enemies" => Scope::default().tag(enemy_condition("Cursed")),
        "against marked enemy" => Scope::default().tag(enemy_condition("Marked")),
        "against marked enemies" => Scope::default().tag(enemy_condition("Marked")),
        "when hitting marked enemy" =>
            Scope::default().tag(enemy_condition("Marked")).keywords(KeywordFlags::HIT),
        "from marked enemy" => Scope::default().tag(enemy_condition("Marked")),
        "to y?o?u?r? ?marked targets?" => Scope::default().tag(enemy_condition("Marked")),
        "against taunted enemies" => Scope::default().tag(enemy_condition("Taunted")),
        "against bleeding enemies" => Scope::default().tag(enemy_condition("Bleeding")),
        "you inflict on bleeding enemies" => Scope::default().tag(enemy_condition("Bleeding")),
        "to bleeding enemies" => Scope::default().tag(enemy_condition("Bleeding")),
        "from bleeding enemies" => Scope::default().tag(enemy_condition("Bleeding")),
        "against poisoned enemies" => Scope::default().tag(enemy_condition("Poisoned")),
        "you inflict on poisoned enemies" => Scope::default().tag(enemy_condition("Poisoned")),
        "to poisoned enemies" => Scope::default().tag(enemy_condition("Poisoned")),
        "against enemies affected by (%d+) or more poisons" =>
            Scope::default().tag(at_least("PoisonStacks", c.num(1)).actor("enemy")),
        "against enemies affected by at least (%d+) poisons" =>
            Scope::default().tag(at_least("PoisonStacks", c.num(1)).actor("enemy")),
        "against enemies affected by incision" =>
            Scope::default().tag(at_least("IncisionStack", 1.0).actor("enemy")),
        "against hindered enemies" => Scope::default().tag(enemy_condition("Hindered")),
        "against maimed enemies" => Scope::default().tag(enemy_condition("Maimed")),
        "you inflict on maimed enemies" => Scope::default().tag(enemy_condition("Maimed")),
        "against blinded enemies" => Scope::default().tag(enemy_condition("Blinded")),
        "from blinded enemies" => Scope::default().tag(enemy_condition("Blinded")),
        "against burning enemies" => Scope::default().tag(enemy_condition("Burning")),
        "against ignited enemies" => Scope::default().tag(enemy_condition("Ignited")),
        "to ignited enemies" => Scope::default().tag(enemy_condition("Ignited")),
        "against electrocuted enemies" => Scope::default().tag(enemy_condition("Electrocuted")),
        "against shocked enemies" => Scope::default().tag(enemy_condition("Shocked")),
        "you inflict on shocked enemies" => Scope::default().tag(enemy_condition("Shocked")),
        "to shocked enemies" => Scope::default().tag(enemy_condition("Shocked")),
        "inflicted on shocked enemies" => Scope::default().tag(enemy_condition("Shocked")),
        "enemies which are shocked" => Scope::default().tag(enemy_condition("Shocked")),
        "against frozen enemies" => Scope::default().tag(enemy_condition("Frozen")),
        "against frozen targets" => Scope::default().tag(enemy_condition("Frozen")),
        "to frozen enemies" => Scope::default().tag(enemy_condition("Frozen")),
        "against chilled enemies" => Scope::default().tag(enemy_condition("Chilled")),
        "you inflict on chilled enemies" => Scope::default().tag(enemy_condition("Chilled")),
        "to chilled enemies" => Scope::default().tag(enemy_condition("Chilled")),
        "inflicted on chilled enemies" => Scope::default().tag(enemy_condition("Chilled")),
        "enemies which are chilled" => Scope::default().tag(enemy_condition("Chilled")),
        "against chilled or frozen enemies" =>
            Scope::default().tag(any_actor_condition("enemy", &["Chilled", "Frozen"])),
        "against frozen, shocked or ignited enemies" =>
            Scope::default().tag(any_actor_condition("enemy", &["Frozen", "Shocked", "Ignited"])),
        "against enemies affected by elemental ailments" => Scope::default()
            .tag(any_actor_condition("enemy", &["Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped"])),
        "against enemies affected by ailments" => Scope::default()
            .tag(any_actor_condition("enemy", &["Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped", "Poisoned", "Bleeding"])),
        "against enemies that are affected by elemental ailments" => Scope::default()
            .tag(any_actor_condition("enemy", &["Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped"])),
        "against enemies that are affected by no elemental ailments" => Scope::default()
            .tag(any_actor_condition("enemy", &["Frozen", "Chilled", "Shocked", "Ignited", "Scorched", "Brittle", "Sapped"]).negated())
            .tag(condition("Effective")),
        "against enemies affected by (%d+) spider's webs" =>
            Scope::default().tag(at_least("Spider's WebStack", c.num(1)).actor("enemy")),
        "against enemies that are not poisoned" =>
            Scope::default().tag(at_least("PoisonStacks", 1.0).actor("enemy").upper()),
        "on targets that are not poisoned" =>
            Scope::default().tag(at_least("PoisonStacks", 1.0).actor("enemy").upper()),
        "against enemies on consecrated ground" =>
            Scope::default().tag(enemy_condition("OnConsecratedGround")),
        "if (%d+)%% of curse duration expired" =>
            Scope::default().tag(at_least("CurseExpired", c.num(1)).actor("enemy")),
        "against enemies with (%w+) exposure" => Scope::default()
            .tag(enemy_condition(&format!("Has{}Exposure", capitalize(c.text(1))))),
        "by s?l?a?i?n? ?frozen enemies" => Scope::default().tag(enemy_condition("Frozen")),
        "by s?l?a?i?n? ?shocked enemies" => Scope::default().tag(enemy_condition("Shocked")),
        "against enemies further than (%d+)m" =>
            Scope::default().tag(at_least("enemyDistance", c.num(1) * 10.0)),
        "against enemies within (%d+) ?me?t?r?e?s?" =>
            Scope::default().tag(at_least("enemyDistance", c.num(1) * 10.0).upper()),
        "on targets within (%d+) ?me?t?r?e?s?" =>
            Scope::default().tag(at_least("enemyDistance", c.num(1) * 10.0).upper()),
        "against slowed enemies" => Scope::default().tag(enemy_condition("Slowed")),
        "per freeze, shock [ao][nr]d? ignite on enemy" =>
            Scope::default().tag(multiplier("FreezeShockIgniteOnEnemy")),
        "per (%d+)%% chill magnitude on enemy" =>
            Scope::default().tag(multiplier("ChillEffect").actor("enemy").div(c.num(1))),
        "per poison affecting enemy" =>
            Scope::default().tag(multiplier("PoisonStack").actor("enemy")),
        "per poison affecting enemy, up to %+([%d%.]+)%%" => Scope::default()
            .tag(multiplier("PoisonStack").actor("enemy").limit(c.num(1)).limit_total()),
        "for each spider's web on the enemy" =>
            Scope::default().tag(multiplier("Spider's WebStack").actor("enemy")),
    }
}
