//! Enemies and corpses that explode.

use crate::mod_parser::modifiers::{base, enemy, explode, flag};
use crate::mod_parser::tags::{at_least, condition, enemy_condition};

special_lines! {
    /// Enemies and corpses that explode.
    pub(in crate::mod_parser) static EXPLOSIONS |c| {
        "enemies you kill have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![])
        },
        "enemies you kill have ?a? ?(%d+)%% chance to explode, dealing (%d+)%% of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![])
        },
        "enemies you or your totems kill have (%d+)%% chance to explode, dealing (%d+)%% of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![])
        },
        "enemies you kill with empowered attacks have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![])
        },
        "enemies you kill while using pride have (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![condition("AffectedByPride")])
        },
        "enemies you kill during effect have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as damage of a random element" => {
            explode(c.num(1), c.text(2), "randomElement", vec![condition("UsingFlask")])
        },
        "lose (%d+)%% life per second while you have no runic ward during effect" => [
            base("LifeDegenPercent", c.num(1))
                .with_tag(condition("NoRunicWard"))
                .with_tag(condition("UsingFlask")),
        ],
        "enemies you kill while affected by glorious madness have a (%d+)%% chance to explode, dealing a (.+) of their life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![condition("AffectedByGloriousMadness")])
        },
        "enemies killed with wand hits have a (%d+)%% chance to explode, dealing a (.+) of their life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![condition("UsingWand")])
        },
        "cursed enemies you or your minions kill have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![enemy_condition("Cursed")])
        },
        "cursed enemies killed by you, or by allies in your presence, have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![enemy_condition("Cursed")])
        },
        "enemies you kill explode, dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![])
        },
        "causes enemies to explode on critical kill, for (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![])
        },
        "enemies on fungal ground you kill explode, dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![enemy_condition("OnFungalGround")])
        },
        "enemies killed with attack or spell hits explode, dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![])
        },
        "shocked enemies you kill explode, dealing (%d+)%% of their life as (.+) damage which cannot shock" => {
            explode(100.0, c.text(1), c.text(2), vec![enemy_condition("Shocked")])
        },
        "bleeding enemies you kill explode, dealing (%d+)%% of their maximum life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![enemy_condition("Bleeding")])
        },
        "burning enemies you kill have a (%d+)%% chance to explode, dealing a (.+) of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![enemy_condition("Burning")])
        },
        "non-aura curses you inflict are not removed from dying enemies" => [],
        "enemies near corpses affected by your curses are blinded" => [
            enemy(flag("Condition:Blinded"))
                .with_tag(at_least("NearbyCorpse", 1.0))
                .with_tag(enemy_condition("Cursed")),
        ],
        "enemies killed near corpses affected by your curses explode, dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![at_least("NearbyCorpse", 1.0), enemy_condition("Cursed")])
        },
        "enemies taunted by your warcries explode on death, dealing (%d+)%% of their maximum life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![enemy_condition("Taunted"), condition("UsedWarcryRecently")])
        },
        "warcries explode corpses dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![])
        },
        "totems explode on death, dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![])
        },
        "nearby corpses explode when you warcry, dealing (%d+)%% of their life as (.+) damage" => {
            explode(100.0, c.text(1), c.text(2), vec![])
        },
        "(%d+)%% chance for enemies you kill to explode, dealing (%d+)%% of their maximum life as (.+) damage" => {
            explode(c.num(1), c.text(2), c.text(3), vec![])
        },
    }
}
