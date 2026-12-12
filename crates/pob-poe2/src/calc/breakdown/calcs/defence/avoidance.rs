//! Evade and deflect chances (`CalcDefence.lua:1532-1579`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::d;

/// The first lines of the evade and deflect breakdowns: the enemy level and accuracy.
pub(in crate::calc) struct Enemy {
    pub level: f64,
    /// Whether the Configuration tab sets the enemy level.
    pub configured: bool,
    pub accuracy: f64,
}

impl Enemy {
    fn lines(&self) -> Vec<String> {
        let how = if self.configured {
            "overridden from"
        } else {
            "can be overridden in"
        };
        vec![
            format!(
                "Enemy level: {} ^8({how} the Configuration tab)",
                d(self.level)
            ),
            format!("Average enemy accuracy: {}", d(self.accuracy)),
        ]
    }
}

/// `breakdown.EvadeChance` and the breakdowns of the evade chance of each hit type. `chances`
/// holds the effective evasion and the evade chance of melee, projectile, spell, and spell
/// projectile hits.
pub(in crate::calc) fn evade(
    b: &mut Breakdowns,
    enemy: &Enemy,
    evade_chance: f64,
    chances: [(f64, f64); 4],
) {
    let mut lines = enemy.lines();
    lines.push(format!("Approximate evade chance: {}%", d(evade_chance)));
    b.set("EvadeChance", lines);
    let kinds = [
        ("MeleeEvadeChance", "melee"),
        ("ProjectileEvadeChance", "projectile"),
        ("SpellEvadeChance", "spell"),
        ("SpellProjectileEvadeChance", "spell projectile"),
    ];
    for ((name, kind), (evasion, chance)) in kinds.into_iter().zip(chances) {
        let mut lines = enemy.lines();
        lines.push(format!("Effective Evasion: {}", d(evasion)));
        lines.push(format!("Approximate {kind} evade chance: {}%", d(chance)));
        b.set(name, lines);
    }
}

/// `breakdown.DeflectChance`.
pub(in crate::calc) fn deflect(b: &mut Breakdowns, enemy: &Enemy, chance: f64) {
    let mut lines = enemy.lines();
    lines.push(format!("Approximate deflect chance: {}%", d(chance)));
    b.set("DeflectChance", lines);
}
