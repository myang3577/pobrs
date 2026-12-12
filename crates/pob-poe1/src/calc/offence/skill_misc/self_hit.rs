//! Damage that a skill deals to the player (`SelfHitDamage`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::super::skill::MainSkill;
use pob_core::breakdown::lua_format::ne;

use crate::calc::breakdown::calcs::defence::self_hit::{
    SelfHitSource, SelfHitText, TakenPart, self_hit_damage,
};
use crate::calc::modlib::round;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::weapon::{DAMAGE_TYPES, is_elemental};

/// A modifier that makes the player take damage.
struct SelfHit {
    /// Type of the damage, for example `Fire`.
    kind: String,
    /// Damage, or a share of another stat in percent.
    value: f64,
    /// Number of hits.
    hits: f64,
    /// What the breakdown says about the modifier.
    source: SelfHitSource,
}

impl SelfHit {
    /// Damage type, with a capital letter.
    fn kind(&self) -> String {
        let first = self.kind.get(..1).unwrap_or_default().to_uppercase();
        format!("{first}{}", self.kind.get(1..).unwrap_or_default())
    }

    /// Damage that the player takes. Each hit has its own mitigation.
    fn taken(&self, db: &dyn ModStore, out: &Poe1CalcOutput) -> f64 {
        let kind = self.kind();
        taken_from_hit(db, out, &kind, self.value)
            .into_iter()
            .map(|part| part.damage * part.mult)
            .sum::<f64>()
            * self.hits
    }

    /// The breakdown of one hit.
    fn breakdown<'a>(&self, parts: &'a [TakenPart<'a>], taken: f64) -> SelfHitText<'a> {
        let source = match self.source {
            SelfHitSource::HeartboundLoop(_) => SelfHitSource::HeartboundLoop(self.hits),
            ref other => other.clone(),
        };
        SelfHitText {
            source,
            base: self.value,
            parts,
            taken,
        }
    }
}

/// The modifiers `name` of the skill. The damage of two items with the modifier adds up.
fn self_hit(
    db: &dyn ModStore,
    (name, source): (&str, SelfHitSource),
    key: &str,
) -> Option<SelfHit> {
    db.list(&[name], &EvalConfig::default())
        .into_iter()
        .filter_map(|value| {
            let ModValue::ListEntry(entry) = value else {
                return None;
            };
            let ModValue::Text(kind) = entry.get("damageType")? else {
                return None;
            };
            Some(SelfHit {
                kind: kind.clone(),
                value: entry.get(key)?.as_number()?,
                hits: 1.0,
                source: source.clone(),
            })
        })
        .reduce(|total, hit| SelfHit {
            value: total.value + hit.value,
            ..hit
        })
}

/// Sets the damage that the skill deals to the player.
pub(in crate::calc::offence) fn calculate(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    out: &mut Poe1CalcOutput,
) {
    let enmity = ("EnmitysEmbraceSelfDamage", SelfHitSource::EnmitysEmbrace);
    let hits: Vec<SelfHit> = [
        trauma(db),
        heartbound_loop(skill, db, out),
        storm_secret(skill, db),
        eye_of_innocence(db, out),
        echoes_of_creation(db, out),
        scolds_bridle(db, out),
        self_hit(db, enmity, "baseDamage"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let taken = hits
        .iter()
        .map(|hit| hit.taken(db, out))
        .reduce(|total, taken| total + taken);
    if let Some(taken) = taken {
        out.set("SelfHitDamage", taken);
    }
    if out.breakdowns.is_some() {
        let parts: Vec<(Vec<TakenPart<'_>>, &SelfHit)> = hits
            .iter()
            .map(|hit| (taken_from_hit(db, out, &hit.kind(), hit.value), hit))
            .collect();
        let texts: Vec<SelfHitText<'_>> = parts
            .iter()
            .map(|(parts, hit)| {
                let taken = parts.iter().map(|part| part.damage * part.mult).sum();
                hit.breakdown(parts, taken)
            })
            .collect();
        if let Some(b) = out.breakdown() {
            self_hit_damage(b, &texts);
        }
    }
}

fn trauma(db: &dyn ModStore) -> Option<SelfHit> {
    let global = EvalConfig::default();
    if !db.flag(&["HasTrauma"], &global) {
        return None;
    }
    let sum = |name: &str| db.sum(ModType::Base, &[name], &global);
    let (per_stack, stacks) = (
        sum("TraumaSelfDamageTakenLife"),
        sum("Multiplier:TraumaStacks").max(1.0),
    );
    let sustainable = !ne(sum("Multiplier:SustainableTraumaStacks"), stacks);
    Some(SelfHit {
        kind: "Physical".to_owned(),
        value: per_stack * stacks,
        hits: 1.0,
        source: SelfHitSource::Trauma(per_stack, stacks, sustainable),
    })
}

fn heartbound_loop(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    out: &Poe1CalcOutput,
) -> Option<SelfHit> {
    let source = SelfHitSource::HeartboundLoop(1.0);
    let mut hit = self_hit(db, ("HeartboundLoopSelfDamage", source), "baseDamage")?;
    hit.hits = out.stat("SummonedMinionsPerCast");
    (skill.skill.name == "Summon Skeletons").then_some(hit)
}

fn storm_secret(skill: &MainSkill<'_>, db: &dyn ModStore) -> Option<SelfHit> {
    let source = ("StormSecretSelfDamage", SelfHitSource::StormSecret);
    let hit = self_hit(db, source, "baseDamage")?;
    (skill.skill.name == "Herald of Thunder").then_some(hit)
}

fn eye_of_innocence(db: &dyn ModStore, out: &Poe1CalcOutput) -> Option<SelfHit> {
    let source = ("EyeOfInnocenceSelfDamage", SelfHitSource::EyeOfInnocence);
    let hit = self_hit(db, source, "baseDamage")?;
    (out.stat("IgniteDPS") > 0.0).then_some(hit)
}

fn echoes_of_creation(db: &dyn ModStore, out: &Poe1CalcOutput) -> Option<SelfHit> {
    let source = (
        "EchoesOfCreationSelfDamage",
        SelfHitSource::EchoesOfCreation(0.0, 0.0, 0.0),
    );
    let mut hit = self_hit(db, source, "dmgMult")?;
    let global = EvalConfig::default();
    let warcries = if db.flag(&["Condition:WarcryMaxHit"], &global) {
        db.sum(ModType::Base, &["Multiplier:ExertingWarcryCount"], &global)
    } else {
        out.stat("GlobalWarcryUptimeRatio") / 100.0
    };
    hit.source = SelfHitSource::EchoesOfCreation(out.stat("Life"), hit.value, warcries);
    hit.value *= out.stat("Life") / 100.0 * warcries;
    Some(hit)
}

fn scolds_bridle(db: &dyn ModStore, out: &Poe1CalcOutput) -> Option<SelfHit> {
    let source = (
        "ScoldsBridleSelfDamage",
        SelfHitSource::ScoldsBridle(0.0, 0.0),
    );
    let mut hit = self_hit(db, source, "dmgMult")?;
    let cost = out.stat("ManaCost");
    hit.source = SelfHitSource::ScoldsBridle(cost, hit.value);
    hit.value *= cost / 100.0;
    (cost > 0.0).then_some(hit)
}

/// The parts of a hit of one type, some of which the player takes as other types
/// (`calcs.applyDmgTakenConversion`).
fn taken_from_hit(
    db: &dyn ModStore,
    out: &Poe1CalcOutput,
    source: &str,
    damage: f64,
) -> Vec<TakenPart<'static>> {
    let global = EvalConfig::default();
    let shifted = DAMAGE_TYPES.map(|kind| {
        let mut names = vec![
            format!("{source}DamageTakenAs{kind}"),
            format!("{source}DamageFromHitsTakenAs{kind}"),
        ];
        if is_elemental(source) {
            names.push(format!("ElementalDamageTakenAs{kind}"));
            names.push(format!("ElementalDamageFromHitsTakenAs{kind}"));
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        db.sum(ModType::Base, &names, &global) / 100.0
    });
    let total: f64 = shifted.iter().sum();
    DAMAGE_TYPES
        .iter()
        .zip(shifted)
        .map(|(kind, share)| {
            let share = if *kind == source {
                (1.0 - total).max(0.0)
            } else {
                share
            };
            TakenPart {
                kind,
                share,
                damage: damage * share,
                mult: taken_multiplier(db, out, kind, damage * share),
            }
        })
        .collect()
}

/// Part of a hit of one type that the player takes.
fn taken_multiplier(db: &dyn ModStore, out: &Poe1CalcOutput, kind: &str, damage: f64) -> f64 {
    let global = EvalConfig::default();
    let mut names = vec![
        "DamageTaken".to_owned(),
        "DamageTakenWhenHit".to_owned(),
        format!("{kind}DamageTaken"),
        format!("{kind}DamageTakenWhenHit"),
    ];
    if is_elemental(kind) {
        names.push("ElementalDamageTaken".to_owned());
        names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let taken = (1.0 + db.sum(ModType::Inc, &names, &global) / 100.0) * db.more(&names, &global);
    let when_hit = |stat: &str, base: &str| {
        let stats = &out.stats;
        let value = stats.get(stat).or_else(|| stats.get(base));
        value.copied().unwrap_or(0.0)
    };
    let flag = |name: String| db.flag(&[&name], &global);
    let resist = if flag(format!("SelfIgnore{kind}Resistance")) {
        0.0
    } else {
        when_hit(&format!("{kind}ResistWhenHit"), &format!("{kind}Resist"))
    };
    let reduction = if flag(format!("SelfIgnoreBase{kind}DamageReduction")) {
        0.0
    } else {
        when_hit(
            &format!("Base{kind}DamageReductionWhenHit"),
            &format!("Base{kind}DamageReduction"),
        )
    };
    let resisted = 1.0 - resist / 100.0;
    let cap = out.stat("DamageReductionMax");
    let applies = if flag(format!("ArmourDoesNotApplyTo{kind}DamageTaken")) {
        0.0
    } else {
        let name = format!("ArmourAppliesTo{kind}DamageTaken");
        db.sum(ModType::Base, &[&name], &global).min(100.0)
    };
    let armour = out.stat("Armour") * applies / 100.0 * (1.0 + out.stat("ArmourDefense"));
    let from_armour = if armour > 0.0 && damage > 0.0 {
        round(armour / (armour + damage * resisted * 5.0) * 100.0).min(cap)
    } else {
        0.0
    };
    let reduced = (from_armour + reduction).min(cap).max(0.0);
    resisted * (1.0 - reduced / 100.0) * taken.max(0.0)
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};

    use super::{Poe1CalcOutput, SelfHit, SelfHitSource, trauma};

    /// Damage that a player with one Trauma stack and these modifiers takes.
    fn self_hit(mods: &[(&str, f64)], flags: &[&str], stats: &[(&str, f64)]) -> f64 {
        let mut db = ModDB::new();
        for name in ["HasTrauma"].iter().chain(flags) {
            db.add_mod(Mod::flag(name));
        }
        for (name, value) in mods {
            db.add_mod(Mod::number(name, ModType::Base, *value));
        }
        let mut out = Poe1CalcOutput::default();
        out.set("DamageReductionMax", 90.0);
        for (name, value) in stats {
            out.set(name, *value);
        }
        trauma(&db).map_or(0.0, |hit| hit.taken(&db, &out))
    }

    #[test]
    fn armour_reduces_each_hit() {
        let mut db = ModDB::new();
        let armour = "ArmourAppliesToPhysicalDamageTaken";
        db.add_mod(Mod::number(armour, ModType::Base, 100.0));
        let mut out = Poe1CalcOutput::default();
        out.set("DamageReductionMax", 90.0);
        out.set("Armour", 1000.0);
        let hit = SelfHit {
            kind: "physical".to_owned(),
            value: 200.0,
            hits: 3.0,
            source: SelfHitSource::EnmitysEmbrace,
        };
        assert!((hit.taken(&db, &out) - 300.0).abs() < 1e-9);
    }

    #[test]
    fn trauma_damage_uses_the_physical_mitigation_of_the_player() {
        let mods = [
            ("TraumaSelfDamageTakenLife", 100.0),
            ("Multiplier:TraumaStacks", 2.0),
            ("PhysicalDamageTakenAsFire", 50.0),
        ];
        let stats = [("BasePhysicalDamageReduction", 20.0), ("FireResist", 75.0)];
        // Half of 200 damage is physical and takes 20% less. The other half is fire.
        assert!((self_hit(&mods, &[], &stats) - (80.0 + 25.0)).abs() < 1e-9);
        let ignored = [
            "SelfIgnoreBasePhysicalDamageReduction",
            "SelfIgnoreFireResistance",
        ];
        assert!((self_hit(&mods, &ignored, &stats) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn trauma_damage_ignores_armour_that_does_not_apply_to_physical_damage() {
        let mods = [
            ("TraumaSelfDamageTakenLife", 200.0),
            ("ArmourAppliesToPhysicalDamageTaken", 100.0),
            ("ArmourAppliesToFireDamageTaken", 100.0),
        ];
        // 2000 armour reduces 200 damage by 2000 / (2000 + 5 * 200) = 67%.
        let stats = [("Armour", 2000.0)];
        assert!((self_hit(&mods, &[], &stats) - 66.0).abs() < 1e-9);
        // Transcendence
        let flags = ["ArmourDoesNotApplyToPhysicalDamageTaken"];
        assert!((self_hit(&mods, &flags, &stats) - 200.0).abs() < 1e-9);
    }
}
