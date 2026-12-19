//! Damage of one type along its conversion path (`calcDamage` of `CalcOffence.lua`), and the
//! luck of its rolls.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::conversion::ConversionTable;
use crate::calc::breakdown::calcs::offense::damage::{Conversion, damage_row};
use crate::calc::modlib::round;
use crate::calc::weapon::DAMAGE_TYPES;

/// Type flags of `dmgTypeFlags` in the order of [`DAMAGE_TYPES`].
pub(in crate::calc::offense) const TYPE_FLAGS: [u8; 5] = [0x01, 0x02, 0x04, 0x08, 0x10];
const ELEMENTAL_FLAGS: u8 = 0x0E;

/// Everything that `calcDamage` reads.
pub(in crate::calc::offense) struct DamageCalc<'a> {
    pub(in crate::calc::offense) db: &'a dyn ModStore,
    pub(in crate::calc::offense) cfg: &'a EvalConfig,
    pub(in crate::calc::offense) table: &'a ConversionTable,
    pub(in crate::calc::offense) base: [(f64, f64); 5],
}

impl DamageCalc<'_> {
    /// Names of the damage modifiers that apply along a conversion path.
    pub(in crate::calc::offense) fn mod_names(flags: u8) -> Vec<String> {
        let mut names = vec!["Damage".to_owned()];
        for (kind, flag) in DAMAGE_TYPES.iter().zip(TYPE_FLAGS) {
            if flags & flag != 0 {
                names.push(format!("{kind}Damage"));
            }
            if *kind == "Fire" && flags & ELEMENTAL_FLAGS != 0 {
                names.push("ElementalDamage".to_owned());
            }
        }
        names
    }

    /// Damage of one type, including damage converted from earlier types. Paths that are still
    /// converting stay fractional.
    pub(in crate::calc::offense) fn damage(
        &self,
        kind: usize,
        path: u8,
        converting: bool,
    ) -> (f64, f64) {
        let destination = converting.then_some(kind);
        self.traced(kind, path, destination, None)
    }

    /// [`Self::damage`] that adds the rows of `breakdown.damageTypes` to `rows`. `destination` is
    /// the type that the damage converts to.
    pub(in crate::calc::offense) fn traced(
        &self,
        kind: usize,
        path: u8,
        destination: Option<usize>,
        mut rows: Option<&mut Vec<Vec<String>>>,
    ) -> (f64, f64) {
        let path = path | TYPE_FLAGS[kind];
        let (mut add_min, mut add_max) = (0.0, 0.0);
        for source in 0..kind {
            let mult = self.table.to[source][kind];
            if mult > 0.0 {
                let (min, max) = self.traced(source, path, Some(kind), rows.as_deref_mut());
                add_min += min * mult;
                add_max += max * mult;
            }
        }
        let converting = destination.is_some();
        let conversion = destination.map(|to| Conversion {
            converted: self.table.conversion[kind][to],
            gain: self.table.gain[kind][to],
            destination: DAMAGE_TYPES[to],
        });
        let name = DAMAGE_TYPES[kind];
        let (base_min, base_max) = self.base[kind];
        if base_min == 0.0 && base_max == 0.0 {
            if let Some(rows) = rows.filter(|_| add_min != 0.0 || add_max != 0.0) {
                rows.push(damage_row(name, None, (add_min, add_max), conversion));
            }
            return Self::finish((add_min, add_max), converting);
        }
        let names = Self::mod_names(path);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (db, cfg) = (self.db, self.cfg);
        let inc = 1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0;
        let more = db.more(&names, cfg);
        if let Some(rows) = rows {
            let scaled = Some(((base_min, base_max), inc, more));
            rows.push(damage_row(name, scaled, (add_min, add_max), conversion));
        }
        let side = |generic: &str, prefix: &str, base: f64, added: f64| {
            let specific = [format!("{prefix}{name}Damage")];
            let specific: Vec<&str> = specific.iter().map(String::as_str).collect();
            let inc_side = 1.0 + db.sum(ModType::Inc, &specific, cfg) / 100.0;
            (base * inc * more * db.more(&[generic], cfg) + added)
                * db.more(&specific, cfg)
                * inc_side
        };
        let min = side("MinDamage", "Min", base_min, add_min);
        let max = side("MaxDamage", "Max", base_max, add_max);
        Self::finish((min, max), converting)
    }

    fn finish((min, max): (f64, f64), converting: bool) -> (f64, f64) {
        if converting {
            (min, max)
        } else {
            (round(min), round(max))
        }
    }
}

pub(in crate::calc::offense) fn damage_rolls(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &str,
    is_crit: bool,
) -> (f64, f64, f64) {
    let type_flag = match kind {
        "Lightning" => "LightningLuckHits",
        "Chaos" => "ChaosLuckyHits",
        "Fire" => "FireLuckyHits",
        "Cold" => "ColdLuckyHits",
        _ => "",
    };
    let ele_lucky = is_elemental_kind(kind) && db.flag(&["ElementalLuckHits"], cfg);
    let mut chance = if db.flag(&["LuckyHits"], cfg)
        || (!is_crit && kind == "Lightning" && db.flag(&["LightningNoCritLucky"], cfg))
        || (is_crit && db.flag(&["CritLucky"], cfg))
        || (!type_flag.is_empty() && db.flag(&[type_flag], cfg))
        || ele_lucky
    {
        1.0
    } else {
        db.sum(ModType::Base, &["LuckyHitsChance"], cfg).min(100.0) / 100.0
    };
    if db.flag(&["UnluckyHits"], cfg) {
        chance -= 1.0;
    }
    let (mut rolls, mut luck_rolls) = (chance, 1.0);
    if db.flag(&["ExtremeLuck"], cfg) {
        rolls *= 2.0;
        luck_rolls = 2.0;
    }
    if db.flag(&["Unexciting"], cfg) {
        rolls = 0.0;
        luck_rolls = 0.0;
    }
    (chance, rolls, luck_rolls + 2.0)
}

fn is_elemental_kind(kind: &str) -> bool {
    matches!(kind, "Fire" | "Cold" | "Lightning")
}
