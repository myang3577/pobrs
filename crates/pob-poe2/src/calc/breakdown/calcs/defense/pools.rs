//! Life, mana, spirit, resistances, block, and dodge (`CalcDefence.lua`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, g, ne, num};

/// A pool and its modifiers (`calcs.doActorLifeManaSpirit`).
pub(in crate::calc) struct Pool {
    pub base: f64,
    /// Base from the conversion of other pools.
    pub extra: f64,
    /// Base after the increased and more modifiers.
    pub total: f64,
    pub inc: f64,
    pub more: f64,
    /// Percent of the base that converts to defenses.
    pub conv: f64,
    pub value: f64,
}

impl Pool {
    fn scaled(&self) -> bool {
        self.inc != 0.0 || ne(self.more, 1.0) || self.total != 0.0
    }

    fn converted_lines(&self, lines: &mut Vec<String>) {
        if self.conv != 0.0 {
            let kept = 1.0 - self.conv / 100.0;
            lines.push(format!("x {} ^8(converted from)", f(kept, 2)));
        }
        if self.extra != 0.0 {
            lines.push(format!("+ {} ^8(converted to)", g(self.extra)));
        }
        if self.conv != 0.0 || self.extra != 0.0 {
            let converted = self.base * (1.0 - self.conv / 100.0) + self.extra;
            lines.push(format!("= {}", g(converted.round())));
        }
    }

    fn scaled_lines(&self, lines: &mut Vec<String>) {
        if self.inc != 0.0 {
            let inc = 1.0 + self.inc / 100.0;
            lines.push(format!("x {} ^8(increased/reduced)", f(inc, 2)));
        }
        if ne(self.more, 1.0) {
            lines.push(format!("x {} ^8(more/less)", f(self.more, 2)));
        }
        if self.total != 0.0 {
            lines.push(format!("+ {} ^8(total)", g(self.total)));
        }
        if self.scaled() {
            lines.push(format!("= {}", g(self.value)));
        }
    }
}

/// `breakdown.Life`, `breakdown.Mana`, and `breakdown.Spirit` (`calcs.doActorLifeManaSpirit`,
/// `CalcDefence.lua:86-123`). The lines of the last calculation replace the earlier ones; the
/// table of the pool stays.
pub(in crate::calc) fn pool(b: &mut Breakdowns, res: &str, parts: &Pool) {
    let mut lines = Vec::new();
    if parts.scaled() || parts.conv != 0.0 || parts.extra != 0.0 {
        lines.push(format!("{} ^8(base)", g(parts.base)));
        parts.converted_lines(&mut lines);
        parts.scaled_lines(&mut lines);
    }
    b.entry(res).lines = lines;
}

/// `breakdown[elem.."Resist"]` and `breakdown["Totem"..elem.."Resist"]`
/// (`CalcDefence.lua:976-987`).
pub(in crate::calc) fn resist(b: &mut Breakdowns, name: &str, (min, max, total): (f64, f64, f64)) {
    b.set(name, limits(("Min", min), max, total));
}

/// The lines `<first>: x%`, `Max: y%`, and `Total: z%`.
fn limits((label, first): (&str, f64), max: f64, total: f64) -> Vec<String> {
    vec![
        format!("{label}: {}%", num(first)),
        format!("Max: {}%", num(max)),
        format!("Total: {}%", num(total)),
    ]
}

/// Values of the block breakdowns.
pub(in crate::calc) struct Block {
    /// Block chance of the shield, or its replacement.
    pub base: f64,
    pub max: f64,
    /// Block chance with the part over the cap.
    pub total: f64,
    pub spell_max: f64,
    /// Spell block chance with the part over the cap.
    pub spell_total: f64,
}

/// `breakdown.BlockChance` and `breakdown.SpellBlockChance` (`CalcDefence.lua:1061-1071`).
pub(in crate::calc) fn block(b: &mut Breakdowns, block: &Block) {
    b.set(
        "BlockChance",
        limits(("Base", block.base), block.max, block.total),
    );
    b.set(
        "SpellBlockChance",
        vec![
            format!("Max: {}%", num(block.spell_max)),
            format!("Total: {}%", num(block.spell_total)),
        ],
    );
}

/// `breakdown.AttackDodgeChance` and `breakdown.SpellDodgeChance` (`CalcDefence.lua:1634-1645`):
/// the base, the maximum, and the total of each. The total is the chance with the part over the
/// maximum, which is the base.
pub(in crate::calc) fn dodge(b: &mut Breakdowns, attack: [f64; 3], spell: [f64; 3]) {
    for (name, [base, max, total]) in [("AttackDodgeChance", attack), ("SpellDodgeChance", spell)] {
        b.set(name, limits(("Base", base), max, total));
    }
}
