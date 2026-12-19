//! Contributions to Full DPS.

use std::fmt::Write as _;

use pob_format::localize_number;

use crate::build_xml::SkillGroup;

/// Contribution of a skill and its actors to Full DPS.
#[derive(Debug, Clone, PartialEq)]
pub struct FullDpsSkillRow {
    /// Zero-based index in the input active skill set.
    pub group_index: usize,
    /// User label, or the name of the first active skill in the group.
    pub group_label: String,
    /// Name of the contributing skill.
    pub skill_name: String,
    /// Skill count used in the calculation.
    pub count: f64,
    /// Counted hit and impale DPS before culling.
    pub hit_dps: f64,
    /// Counted damage over time after the global cap and before culling.
    pub dot_dps: f64,
    /// Hit and damage over time DPS with the Full DPS culling multiplier.
    pub combined_dps: f64,
    /// Percentage of Full DPS contributed by this skill.
    pub share_percent: f64,
}

/// A part of Full DPS: the hits of a skill, or an effect of which only the best or the sum counts
/// (`fullDPS.skills`).
#[derive(Debug, Clone, PartialEq)]
pub struct FullDpsPart {
    /// Name of the skill or of the effect.
    pub name: String,
    /// Skill count used in the calculation.
    pub count: f64,
    /// DPS of all copies.
    pub dps: f64,
    /// Skill that has the best effect.
    pub source: Option<String>,
    /// Name of the trigger of the skill (`infoTrigger`).
    pub trigger: Option<String>,
    /// Line under the row (`skillPart`): the selected part of the skill, or the minion and its
    /// skill. `None` when the skill has neither.
    pub skill_part: Option<String>,
}

impl FullDpsPart {
    /// The hits of `count` copies of a skill. `dps` is the DPS of one copy.
    #[must_use]
    pub fn skill(name: &str, count: f64, dps: f64) -> Self {
        Self {
            name: name.to_owned(),
            count,
            dps: dps * count,
            source: None,
            trigger: None,
            skill_part: None,
        }
    }

    /// The same part with the name of the trigger of the skill.
    #[must_use]
    pub fn triggered_by(self, trigger: Option<&str>) -> Self {
        Self {
            trigger: trigger.map(str::to_owned),
            ..self
        }
    }

    /// The same part with the line `skill_part` under its row.
    #[must_use]
    pub fn with_skill_part(self, skill_part: Option<&str>) -> Self {
        Self {
            skill_part: skill_part.map(str::to_owned),
            ..self
        }
    }

    /// An effect with the sum of all skills, or the effect of the skill `source`.
    #[must_use]
    pub fn effect(name: &str, dps: f64, source: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            count: 1.0,
            dps,
            source: source.map(str::to_owned),
            trigger: None,
            skill_part: None,
        }
    }

    /// The parts of Full DPS with a DPS above zero: the `skills`, the `best` effects that `names`
    /// names, and the `sums` of effects of all skills. `best` holds the index in `skills` of the
    /// part that has the effect.
    #[must_use]
    pub fn list(
        mut skills: Vec<Self>,
        (names, best): (&[&str], &[(f64, usize)]),
        sums: &[(&str, f64)],
    ) -> Vec<Self> {
        let effects: Vec<Self> = names
            .iter()
            .zip(best)
            .map(|(name, (dps, index))| {
                let source = skills.get(*index).map(|part| part.name.as_str());
                Self::effect(name, *dps, source)
            })
            .collect();
        skills.extend(effects);
        skills.extend(
            sums.iter()
                .map(|(name, dps)| Self::effect(name, *dps, None)),
        );
        skills.retain(|part| part.dps > 0.0);
        skills
    }
}

impl FullDpsSkillRow {
    /// Starts a row for one skill in an input socket group.
    #[must_use]
    pub fn new(group_index: usize, group_label: &str, skill_name: &str, count: f64) -> Self {
        Self {
            group_index,
            group_label: group_label.to_owned(),
            skill_name: skill_name.to_owned(),
            count,
            hit_dps: 0.0,
            dot_dps: 0.0,
            combined_dps: 0.0,
            share_percent: 0.0,
        }
    }

    pub(super) fn detail(&self) -> String {
        let mut detail = self.group_label.clone();
        if self.count.is_finite() {
            let _ = write!(
                detail,
                " · Count {}",
                localize_number(&self.count.to_string())
            );
        }
        for (label, value, suffix) in [
            ("Hit ", self.hit_dps, ""),
            ("DoT ", self.dot_dps, ""),
            ("", self.share_percent, "%"),
        ] {
            if value.is_finite() {
                let text = localize_number(&format!("{value:.2}"));
                let _ = write!(detail, " · {label}{text}{suffix}");
            }
        }
        detail
    }

    /// Returns the group label used by the rows for a socket group.
    #[must_use]
    pub fn group_label<'a>(group: &'a SkillGroup, first_skill: &'a str) -> &'a str {
        group
            .label
            .as_deref()
            .filter(|label| !label.is_empty())
            .unwrap_or(first_skill)
    }

    /// Keeps the strongest contribution of a non-stacking effect and its row index.
    pub fn track_best_dot(best: &mut (f64, usize), value: f64, row_index: usize) {
        if value > best.0 {
            *best = (value, row_index);
        }
    }

    /// Credits non-stacking effects once, applies the `DoT` cap, and sets shares.
    pub fn finish(
        rows: &mut [Self],
        best_dot: &[(f64, usize)],
        full_dot: f64,
        cull: f64,
        full_dps: f64,
    ) {
        for &(dps, index) in best_dot {
            if let Some(row) = rows.get_mut(index) {
                row.dot_dps += dps;
            }
        }
        let uncapped_dot: f64 = rows.iter().map(|row| row.dot_dps).sum();
        let dot_scale = if uncapped_dot.is_finite()
            && full_dot.is_finite()
            && full_dot >= 0.0
            && uncapped_dot > full_dot
            && uncapped_dot > 0.0
        {
            full_dot / uncapped_dot
        } else {
            1.0
        };
        for row in rows {
            row.dot_dps = finite_or_zero(row.dot_dps * dot_scale);
            row.combined_dps = finite_or_zero((row.hit_dps + row.dot_dps) * cull);
            row.share_percent = if full_dps.is_finite() && full_dps > 0.0 {
                finite_or_zero(row.combined_dps / full_dps * 100.0)
            } else {
                0.0
            };
        }
    }
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}
