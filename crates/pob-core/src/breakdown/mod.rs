//! Numeric modifier contributors to calculated stats.

pub mod ailment;
mod calc;
mod chain;
#[cfg(test)]
mod chain_tests;
pub mod defence;
pub mod degen;
mod full_dps;
pub mod lua_format;
pub mod offence;
pub mod pvp;
mod slots;
pub mod warcry;

pub use self::calc::{BreakdownTable, Breakdowns, CalcBreakdown};
pub use self::chain::{AreaBreakpoints, MultiChain, area, crit_dot, dot, simple};
pub use self::full_dps::{FullDpsPart, FullDpsSkillRow};
pub use self::slots::{SlotRow, gear_only, slot_table};

use serde::{Deserialize, Serialize};

use crate::mod_db::{EvalConfig, KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType};

/// Modifier contributors and the calculated value of one output stat.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StatBreakdown {
    /// Key of the calculated output stat.
    pub stat_key: String,
    /// Value reported by the calculation, including conversions, rounding, and limits.
    pub final_value: f64,
    /// Sum of the primary flat and inherent base values, in the main hand for weapon passes.
    pub base_total: f64,
    /// Sum of the primary additive percentage modifiers, in the main hand for weapon passes.
    pub inc_total: f64,
    /// Product of the primary more factors, with the calculation's query rounding.
    pub more_mult: f64,
    /// Flat amount added after applying the primary scaling.
    pub post_scaling_total: f64,
    /// Numeric override selected for the primary value, if any.
    pub override_value: Option<f64>,
    /// Primary modifiers and inputs to separate calculation steps, such as caps.
    pub entries: Vec<BreakdownEntry>,
    /// Inputs and intermediate values from the stat formula.
    #[serde(default)]
    pub components: Vec<BreakdownComponent>,
}

/// Display unit for a formula input.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BreakdownUnit {
    /// Unscaled number.
    Number,
    /// Percentage on a scale of 0 to 100.
    Percent,
    /// Factor applied by multiplication.
    Multiplier,
    /// Rate per second.
    PerSecond,
}

/// One input or intermediate value in a stat formula.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BreakdownComponent {
    /// Display label.
    pub label: String,
    /// Numeric value in the given unit.
    pub value: f64,
    /// Display unit.
    pub unit: BreakdownUnit,
    /// Context for interpreting the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Modifier flag, tag, and raw-value metadata displayed in Calcs breakdown tables.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ModMetadata {
    /// Required modifier flags (`ModFlag`).
    pub flags: ModFlags,
    /// Required skill keyword flags (`KeywordFlag`).
    pub keyword_flags: KeywordFlags,
    /// Modifier condition/scaling tags.
    pub tags: Vec<ModTag>,
    /// Unscaled numeric value of the modifier before tags apply.
    pub raw_value: Option<f64>,
}

impl ModMetadata {
    /// Extracts display metadata from `source_mod`, or `None` when no flags or tags are set.
    #[must_use]
    pub fn from_mod(source_mod: &Mod) -> Option<Self> {
        if source_mod.flags.is_empty()
            && source_mod.keyword_flags.is_empty()
            && source_mod.tags.is_empty()
        {
            return None;
        }
        Some(Self {
            flags: source_mod.flags,
            keyword_flags: source_mod.keyword_flags,
            tags: source_mod.tags.clone(),
            raw_value: source_mod.value.as_number(),
        })
    }
}

/// One evaluated numeric modifier or inherent base value.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BreakdownEntry {
    /// Name used by the calculator, such as `ElementalResist`.
    pub mod_name: String,
    /// Kind of numeric modifier.
    pub mod_type: ModType,
    /// Value in modifier units, after evaluating its tags.
    pub value: f64,
    /// Modifier source label, such as `Tree:Heart of the Warrior`.
    pub source: String,
    /// Whether this row contributes to the primary totals or override.
    pub primary: bool,
    /// Optional flag and tag metadata for Calcs breakdown modifier tables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<ModMetadata>,
}

impl StatBreakdown {
    /// Starts an empty breakdown for `stat_key`.
    #[must_use]
    pub fn new(stat_key: &str) -> Self {
        Self {
            stat_key: stat_key.to_owned(),
            final_value: 0.0,
            base_total: 0.0,
            inc_total: 0.0,
            more_mult: 1.0,
            post_scaling_total: 0.0,
            override_value: None,
            entries: Vec::new(),
            components: Vec::new(),
        }
    }

    /// Records finite inputs to the stat formula.
    pub fn add_components(&mut self, values: &[(&str, f64, BreakdownUnit)]) {
        self.components
            .extend(values.iter().filter(|(_, value, _)| value.is_finite()).map(
                |&(label, value, unit)| BreakdownComponent {
                    label: label.to_owned(),
                    value,
                    unit,
                    detail: None,
                },
            ));
    }

    /// Records formula inputs already present in the calculation output.
    pub fn add_stat_components(
        &mut self,
        get: impl Fn(&str) -> Option<f64>,
        stats: &[(&str, &str, BreakdownUnit)],
    ) {
        for &(stat, label, unit) in stats {
            if let Some(value) = get(stat) {
                self.add_components(&[(label, value, unit)]);
            }
        }
    }

    /// Records hit-count inputs to effective hit pool, including recovery and avoidance.
    pub fn add_ehp_components(&mut self, get: impl Fn(&str) -> Option<f64>) {
        use BreakdownUnit::{Multiplier, Number, Percent};
        self.add_stat_components(
            &get,
            &[
                ("totalEnemyDamageIn", "Incoming damage per hit", Number),
                ("totalTakenHit", "Damage taken per damaging hit", Number),
                (
                    "NumberOfDamagingHits",
                    "Damaging hits the pool can take",
                    Number,
                ),
                (
                    "ConfiguredDamageChance",
                    "Configured damage chance",
                    Percent,
                ),
                (
                    "NumberOfMitigatedDamagingHits",
                    "Hits survived with mitigation and recovery",
                    Number,
                ),
                ("ConfiguredNotHitChance", "Chance to avoid the hit", Percent),
                ("TotalNumberOfHits", "Incoming hits survived", Number),
            ],
        );
        if let (Some(incoming), Some(taken)) = (get("totalEnemyDamageIn"), get("totalTakenHit"))
            && incoming > 0.0
        {
            self.add_components(&[("Weighted damage taken", taken / incoming, Multiplier)]);
        }
    }

    /// Records the factors applied to base ailment DPS.
    pub fn add_ailment_dps_components(
        &mut self,
        (base, effect, rate, taken, stacks): (f64, f64, f64, f64, f64),
        cap: f64,
    ) {
        use BreakdownUnit::{Multiplier, Number, PerSecond};
        self.add_components(&[
            ("Base ailment DPS", base, PerSecond),
            ("Ailment effect factor", effect, Multiplier),
            ("Ailment damage rate factor", rate, Multiplier),
            ("Enemy damage taken factor", taken, Multiplier),
            ("Applied stacks", stacks, Number),
            ("DoT cap", cap, PerSecond),
        ]);
    }

    /// Records the factors used to calculate regeneration for a resource.
    pub fn add_regen_components(
        &mut self,
        pool: f64,
        flat: f64,
        percent: f64,
        inc: f64,
        more: f64,
    ) {
        use BreakdownUnit::{Multiplier, Number, PerSecond, Percent};
        self.add_components(&[
            ("Resource pool", pool, Number),
            ("Flat regeneration", flat, PerSecond),
            ("Pool regenerated per second", percent, Percent),
            ("Increased regeneration", inc, Percent),
            ("More regeneration factor", more, Multiplier),
        ]);
    }

    /// Records the factors used to calculate melee evasion.
    pub fn add_evasion_components(
        &mut self,
        (evasion, accuracy, flat, enemy_hit, factor, cap): (f64, f64, f64, f64, f64, f64),
    ) {
        use BreakdownUnit::{Multiplier, Number, Percent};
        self.add_components(&[
            ("Melee evasion", evasion, Number),
            ("Enemy accuracy", accuracy, Number),
            ("Added evade chance", flat, Percent),
            ("Enemy hit chance factor", enemy_hit, Multiplier),
            ("Evade chance factor", factor, Multiplier),
            ("Evade chance cap", cap, Percent),
        ]);
    }

    /// Records movement and action speed inputs to effective movement speed.
    pub fn add_movement_components(&mut self, get: impl Fn(&str) -> Option<f64>) {
        self.add_stat_components(
            get,
            &[
                (
                    "MovementSpeedMod",
                    "Movement speed",
                    BreakdownUnit::Multiplier,
                ),
                ("ActionSpeedMod", "Action speed", BreakdownUnit::Multiplier),
            ],
        );
    }

    /// Records each skill's contribution to Full DPS.
    pub fn add_full_dps_components(&mut self, rows: &[FullDpsSkillRow]) {
        let previous = self.components.len();
        self.components.extend(
            rows.iter()
                .filter(|row| row.combined_dps.is_finite())
                .map(|row| BreakdownComponent {
                    label: row.skill_name.clone(),
                    value: row.combined_dps,
                    unit: BreakdownUnit::PerSecond,
                    detail: Some(full_dps_detail(row)),
                }),
        );
        if self.components.len() == previous {
            self.add_components(&[("Included skills", 0.0, BreakdownUnit::Number)]);
        }
    }

    /// Adds the base, increased, and more queries of a scaled value.
    pub fn add_scaled(&mut self, db: &dyn ModStore, names: &[&str], cfg: &EvalConfig) {
        self.add_query(db, ModType::Base, names, cfg);
        self.add_scale(db, names, cfg, true);
    }

    /// Adds scaling queries and includes their totals when this is the primary calculation.
    pub fn add_scale(
        &mut self,
        db: &dyn ModStore,
        names: &[&str],
        cfg: &EvalConfig,
        primary: bool,
    ) {
        if primary {
            self.add_query(db, ModType::Inc, names, cfg);
            self.add_query(db, ModType::More, names, cfg);
        } else {
            self.add_scaling_entries(db, names, cfg);
        }
    }

    /// Includes increased and more modifiers from a separate calculation step.
    pub fn add_scaling_entries(&mut self, db: &dyn ModStore, names: &[&str], cfg: &EvalConfig) {
        self.add_entries(db, ModType::Inc, names, cfg);
        self.add_entries(db, ModType::More, names, cfg);
    }

    /// Adds a primary query's total and its evaluated modifiers.
    pub fn add_query(
        &mut self,
        db: &dyn ModStore,
        kind: ModType,
        names: &[&str],
        cfg: &EvalConfig,
    ) {
        match kind {
            ModType::Base => self.base_total += db.sum(kind, names, cfg),
            ModType::Inc => self.inc_total += db.sum(kind, names, cfg),
            ModType::More => self.more_mult *= db.more(names, cfg),
            ModType::Override => {
                self.override_value = db.override_val(names, cfg).and_then(|v| v.as_number());
            }
            _ => {}
        }
        let primary = matches!(
            kind,
            ModType::Base | ModType::Inc | ModType::More | ModType::Override
        );
        self.record_query(db, kind, names, cfg, primary);
    }

    /// Adds the evaluated modifiers of another query without changing the primary totals.
    pub fn add_entries(
        &mut self,
        db: &dyn ModStore,
        kind: ModType,
        names: &[&str],
        cfg: &EvalConfig,
    ) {
        self.record_query(db, kind, names, cfg, false);
    }

    fn record_query(
        &mut self,
        db: &dyn ModStore,
        kind: ModType,
        names: &[&str],
        cfg: &EvalConfig,
        primary: bool,
    ) {
        let previous = self.entries.len();
        let mut next = Vec::new();
        for entry in db.tabulate_numeric(kind, names, cfg) {
            let Some(value) = entry.value.as_number() else {
                continue;
            };
            let meta = ModMetadata::from_mod(&entry.source_mod);
            let row = BreakdownEntry {
                mod_name: entry.source_mod.name,
                mod_type: kind,
                value,
                source: entry
                    .source_mod
                    .source
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Unknown".to_owned()),
                primary,
                meta,
            };
            next.push(row);
        }
        for (index, row) in next.iter().enumerate() {
            let seen = self.entries[..previous]
                .iter()
                .filter(|e| *e == row)
                .count();
            let repeats = next[..index].iter().filter(|e| *e == row).count();
            if seen <= repeats {
                self.entries.push(row.clone());
            }
        }
    }

    /// Adds a flat value supplied outside the modifier database, such as an item defence.
    pub fn add_base(&mut self, name: &str, value: f64, source: &str) {
        self.base_total += value;
        if value != 0.0 {
            self.record_value(name, ModType::Base, value, source, true);
        }
    }

    /// Appends a flat value from a separate step or weapon pass.
    pub fn add_base_entry(&mut self, name: &str, value: f64, source: &str) {
        if value != 0.0 {
            self.record_value(name, ModType::Base, value, source, false);
        }
    }

    /// Adds an amount from a separate calculation step after primary scaling.
    pub fn add_post_scaling(&mut self, name: &str, value: f64, source: &str) {
        self.post_scaling_total += value;
        self.add_base_entry(name, value, source);
    }

    /// Records a rule that replaces the primary value.
    pub fn set_override(&mut self, name: &str, value: f64, source: &str) {
        self.override_value = Some(value);
        self.record_value(name, ModType::Override, value, source, true);
    }

    fn record_value(
        &mut self,
        name: &str,
        mod_type: ModType,
        value: f64,
        source: &str,
        primary: bool,
    ) {
        self.entries.push(BreakdownEntry {
            mod_name: name.to_owned(),
            mod_type,
            value,
            source: source.to_owned(),
            primary,
            meta: None,
        });
    }
}

fn full_dps_detail(row: &FullDpsSkillRow) -> String {
    use std::fmt::Write as _;

    let mut detail = row.group_label.clone();
    if row.count.is_finite() {
        let _ = write!(detail, " · Count {}", row.count);
    }
    for (label, value, suffix) in [
        ("Hit ", row.hit_dps, ""),
        ("DoT ", row.dot_dps, ""),
        ("", row.share_percent, "%"),
    ] {
        if value.is_finite() {
            let _ = write!(detail, " · {label}{value:.2}{suffix}");
        }
    }
    detail
}

#[cfg(test)]
mod tests {
    use super::{BreakdownUnit::Number, FullDpsSkillRow, StatBreakdown};

    #[test]
    fn breakdown_decodes_without_components() -> Result<(), serde_json::Error> {
        let json = r#"{
            "stat_key": "Life", "final_value": 0.0, "base_total": 0.0, "inc_total": 0.0,
            "more_mult": 1.0, "post_scaling_total": 0.0, "override_value": null, "entries": []
        }"#;
        assert_eq!(
            serde_json::from_str::<StatBreakdown>(json)?,
            StatBreakdown::new("Life")
        );
        Ok(())
    }

    #[test]
    fn breakdown_components_keep_only_finite_values() {
        let mut b = StatBreakdown::new("Life");
        b.add_components(&[
            ("Base life", 42.0, Number),
            ("Undefined", f64::NAN, Number),
            ("Unbounded", f64::INFINITY, Number),
            ("Negative unbounded", f64::NEG_INFINITY, Number),
        ]);
        assert_eq!(b.components.len(), 1);
        assert_eq!(b.components[0].label, "Base life");
    }

    #[test]
    fn full_dps_rows_handle_zero_negative_and_non_finite_totals() {
        let cases: [(f64, f64); 4] = [
            (0.0, 0.0),
            (-1.0, 8.0),
            (f64::NAN, 8.0),
            (f64::INFINITY, 8.0),
        ];
        for (full_dot, expected_dot) in cases {
            let mut row = FullDpsSkillRow::new(0, "Skill", "Skill", 1.0);
            row.dot_dps = 8.0;
            row.share_percent = 100.0;
            FullDpsSkillRow::finish(std::slice::from_mut(&mut row), &[], full_dot, 1.0, full_dot);
            assert_eq!(row.dot_dps.to_bits(), expected_dot.to_bits());
            assert_eq!(row.combined_dps.to_bits(), expected_dot.to_bits());
            assert_eq!(row.share_percent.to_bits(), 0.0f64.to_bits());
        }
    }

    #[test]
    fn full_dps_rows_drop_non_finite_damage_and_overflowing_shares() {
        let mut invalid = FullDpsSkillRow::new(0, "Invalid", "Invalid", 1.0);
        invalid.dot_dps = f64::INFINITY;
        invalid.hit_dps = f64::NAN;
        let mut finite = FullDpsSkillRow::new(1, "Finite", "Finite", 1.0);
        finite.dot_dps = 10.0;
        let mut rows = [invalid, finite];
        FullDpsSkillRow::finish(&mut rows, &[], 5.0, 1.0, f64::MIN_POSITIVE);
        assert_eq!(rows[0].dot_dps.to_bits(), 0.0f64.to_bits());
        assert_eq!(rows[0].combined_dps.to_bits(), 0.0f64.to_bits());
        assert_eq!(rows[1].dot_dps.to_bits(), 10.0f64.to_bits());
        assert!(rows.iter().all(|row| row.share_percent == 0.0));
    }

    #[test]
    fn full_dps_components_omit_non_finite_details_and_have_a_fallback() {
        let mut row = FullDpsSkillRow::new(0, "Group", "Skill", 1.0);
        row.hit_dps = f64::NAN;
        row.dot_dps = f64::INFINITY;
        row.share_percent = f64::NEG_INFINITY;
        let mut b = StatBreakdown::new("FullDPS");
        b.add_full_dps_components(std::slice::from_ref(&row));
        assert_eq!(b.components[0].detail.as_deref(), Some("Group · Count 1"));

        b.components.clear();
        row.combined_dps = f64::NAN;
        b.add_full_dps_components(&[row]);
        assert_eq!(b.components[0].label, "Included skills");
    }
}
