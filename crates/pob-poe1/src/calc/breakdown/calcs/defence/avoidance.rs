//! Block, dodge, evasion, movement speed, and light radius (`CalcDefence.lua` `calcs.defence`).

use pob_core::breakdown::lua_format::{d, f, ne, num};
use pob_core::breakdown::{Breakdowns, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// `breakdown.BlockChance` (`CalcDefence.lua:740-745`).
pub(in crate::calc) fn block(b: &mut Breakdowns, base: f64, max: f64, total: f64) {
    b.set(
        "BlockChance",
        vec![
            format!("Base: {}%", num(base)),
            format!("Max: {}%", num(max)),
            format!("Total: {}%", num(total)),
        ],
    );
}

/// `breakdown.SpellBlockChance` (`CalcDefence.lua:746-749`).
pub(in crate::calc) fn spell_block(b: &mut Breakdowns, max: f64, total: f64) {
    b.set(
        "SpellBlockChance",
        vec![
            format!("Max: {}%", num(max)),
            format!("Total: {}%", num(total)),
        ],
    );
}

/// `breakdown.AttackDodgeChance` and `breakdown.SpellDodgeChance` (`CalcDefence.lua:1214-1225`).
/// The total is the chance and the amount over the cap.
pub(in crate::calc) fn dodge(b: &mut Breakdowns, name: &str, (base, max): (f64, f64)) {
    let capped = base.min(max);
    let total = capped + (base - max).max(0.0);
    b.set(
        name,
        vec![
            format!("Base: {}%", num(base)),
            format!("Max: {}%", num(max)),
            format!("Total: {}%", num(total)),
        ],
    );
}

/// Inputs of the evade chance breakdowns.
pub(in crate::calc) struct Evade {
    /// Level of the enemy, and whether the configuration sets it.
    pub level: f64,
    pub level_configured: bool,
    pub accuracy: f64,
    pub chance: f64,
    /// Evasion and evade chance against melee and projectile attacks.
    pub melee: (f64, f64),
    pub projectile: (f64, f64),
}

/// `breakdown.EvadeChance`, `MeleeEvadeChance`, and `ProjectileEvadeChance`
/// (`CalcDefence.lua:1131-1150`).
pub(in crate::calc) fn evade(b: &mut Breakdowns, evade: &Evade) {
    let head = || {
        vec![
            format!(
                "Enemy level: {} ^8({} the Configuration tab)",
                d(evade.level),
                if evade.level_configured {
                    "overridden from"
                } else {
                    "can be overridden in"
                }
            ),
            format!("Average enemy accuracy: {}", d(evade.accuracy)),
        ]
    };
    let mut lines = head();
    lines.push(format!("Approximate evade chance: {}%", d(evade.chance)));
    b.set("EvadeChance", lines);
    for (name, label, (stat, chance)) in [
        ("MeleeEvadeChance", "melee", evade.melee),
        ("ProjectileEvadeChance", "projectile", evade.projectile),
    ] {
        let mut lines = head();
        lines.push(format!("Effective Evasion: {}", d(stat)));
        lines.push(format!("Approximate {label} evade chance: {}%", d(chance)));
        b.set(name, lines);
    }
}

/// `breakdown.EffectiveMovementSpeedMod` (`CalcDefence.lua:1576-1582`).
pub(in crate::calc) fn movement_speed(b: &mut Breakdowns, movement: f64, action: f64) {
    let mut lines = Vec::new();
    MultiChain::new(None)
        .factor(
            format!("{} ^8(movement speed modifier)", f(movement, 2)),
            movement,
        )
        .factor(
            format!("{} ^8(action speed modifier)", f(action, 2)),
            action,
        )
        .total(format!(
            "= {} ^8(effective movement speed modifier)",
            f(movement * action, 2)
        ))
        .write(&mut lines);
    b.set("EffectiveMovementSpeedMod", lines);
}

/// `breakdown.mod`: the increased and more modifiers of `names`. `None` when there are none.
pub(in crate::calc) fn modifier(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    names: &[&str],
) -> Option<Vec<String>> {
    let inc = db.sum(ModType::Inc, names, cfg);
    let more = db.more(names, cfg);
    (inc != 0.0 || ne(more, 1.0)).then(|| {
        vec![
            format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
            format!("x {} ^8(more/less)", f(more, 2)),
            format!("= {}", f((1.0 + inc / 100.0) * more, 2)),
        ]
    })
}
