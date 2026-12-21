//! Trigger rates from curses and Cursed Ground.

use pob_core::breakdown::lua_format::f;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::sources::{Source, SourceRule};
use super::{PreparedSkill, SkillKey, TriggerContext};

const CHOOSES_DOOM_SOURCE: &str = "ChoosesDoomBlastSource";
const USES_CURSE_OVERLAPS: &str = "UsesCurseOverlaps";

pub(in crate::calc) const DOOM_CONFIG_FLAGS: [&str; 2] = [CHOOSES_DOOM_SOURCE, USES_CURSE_OVERLAPS];

pub(super) struct CurseRate {
    pub(super) rate: f64,
    pub(super) flags: Vec<&'static str>,
    lines: Vec<String>,
}

impl CurseRate {
    pub(super) fn breakdown(mut self) -> Vec<String> {
        self.lines
            .push(format!("= {} ^8(Effective source rate)", f(self.rate, 2)));
        self.lines
    }
}

impl TriggerContext<'_> {
    /// Imminent Doom triggers when a curse expires, is replaced, or is detonated by Hexblast.
    pub(super) fn curse_removal_rate(
        &self,
        source: &Source<'_>,
        waiting: &[SkillKey],
    ) -> CurseRate {
        let name = &source.main.skill.name;
        let cast_rate = source.hits.speed;
        let mut result = CurseRate {
            rate: cast_rate,
            flags: Vec::new(),
            lines: vec![format!("{} ^8({name} cast rate)", f(cast_rate, 2))],
        };
        if source.skill.data("curseZone") != 0.0 {
            return result;
        }
        result.flags.push(CHOOSES_DOOM_SOURCE);
        let expiration = source.out.number("Duration").filter(|&time| time > 0.0);
        match self.env.config.text("doomBlastSource") {
            Some("hexblast") => {
                let rule = SourceRule::default();
                let hexblast = self
                    .sources(rule, waiting)
                    .filter(|skill| skill.main.skill.id == "HexblastPlayer")
                    .map(|skill| skill.hits.speed)
                    .fold(0.0_f64, f64::max);
                if cast_rate > 0.0 && hexblast > 0.0 {
                    let cast_time = 1.0 / cast_rate;
                    let delay = source.out.number("CurseDelay").unwrap_or(0.0);
                    let wait = (1.0 / hexblast).max(delay);
                    result.rate = 1.0 / (cast_time + wait);
                    result.lines = vec![format!(
                        "1 / ({} + {}) ^8({name} cast time, then Hexblast once the curse applies)",
                        f(cast_time, 2),
                        f(wait, 2),
                    )];
                }
            }
            mode => {
                if mode != Some("replacement")
                    && let Some(time) = expiration.filter(|time| 1.0 / time < cast_rate)
                {
                    result.rate = 1.0 / time;
                    result.lines = vec![format!("1 / {} ^8({name} duration)", f(time, 2))];
                } else {
                    result.flags.push(USES_CURSE_OVERLAPS);
                    let overlaps = self
                        .env
                        .db
                        .sum(
                            ModType::Base,
                            &["Multiplier:CurseOverlaps"],
                            &EvalConfig::default(),
                        )
                        .max(1.0);
                    result.rate *= overlaps;
                    if overlaps > 1.0 {
                        result
                            .lines
                            .push(format!("x {overlaps} ^8(curse overlaps)"));
                    }
                }
            }
        }
        result
    }
}

/// Each active Cursed Ground area spawns frogs at the supported interval.
pub(super) fn frog_rate(source: &Source<'_>, triggered: &PreparedSkill<'_>) -> CurseRate {
    let skill = &source.skill;
    let cast_rate = source.hits.speed;
    let areas = (1.0 + 2.0 * skill.data("spellCascadesPerSide"))
        * source.out.number("Repeats").unwrap_or(1.0);
    let limit = skill
        .setup
        .data
        .get("curseZoneLimit")
        .copied()
        .unwrap_or(1.0)
        + skill.db.sum(ModType::Base, &["SkillLimit"], &skill.cfg);
    let duration = source.out.number("Duration").unwrap_or(0.0);
    let interval = triggered
        .db
        .sum(ModType::Base, &["ToadSpawnInterval"], &triggered.cfg)
        / 1000.0;
    let rate = if interval > 0.0 {
        (cast_rate * areas * duration).min(limit) / interval
    } else {
        0.0
    };
    let lines = vec![
        format!(
            "min({} x {areas} x {}s, {limit}) ^8(active Cursed Ground areas: cast rate x areas per cast x duration, limit)",
            f(cast_rate, 2),
            f(duration, 2),
        ),
        format!("/ {}s ^8(Frog spawn interval)", f(interval, 2)),
    ];
    CurseRate {
        rate,
        flags: Vec::new(),
        lines,
    }
}
