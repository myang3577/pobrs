//! Rules of single skills: the Lua functions of `Data/Skills/*.lua` (`initialFunc`,
//! `preSkillTypeFunc`, `preDamageFunc`, and `postCritFunc`).

mod area_overlap;
mod base_damage;
pub(in crate::calc::offense) mod brands;
mod explosion;
mod hit_time;
mod projectiles;
mod scaling;
mod stages;
mod supports;
mod traps;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

pub(super) use self::brands::attached as attached_brands;
pub(super) use self::explosion::{
    record_combined as record_explosion_combined, record_hit as record_explosion_hit,
};
pub(super) use self::supports::unleash;
use super::hit::ruthless::RuthlessBlows;
use super::skill::MainSkill;
use crate::calc::modlib::{set_skill_data, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// State that the function of a skill reads and changes.
pub(super) struct SkillFunc<'r, 'b> {
    pub(super) env: &'r Env<'r>,
    pub(super) skill: &'r MainSkill<'r>,
    pub(super) db: &'r mut ModDB<'b>,
    pub(super) cfg: &'r EvalConfig,
    pub(super) out: &'r mut Poe1CalcOutput,
}

impl SkillFunc<'_, '_> {
    fn id(&self) -> &str {
        &self.skill.skill.id
    }

    /// Selected part, or zero for a skill without parts.
    fn part(&self) -> u32 {
        self.cfg.skill_part.unwrap_or(0)
    }

    fn data_opt(&self, key: &str) -> Option<f64> {
        skill_data_num(self.db, self.cfg, key)
    }

    fn data(&self, key: &str) -> f64 {
        self.data_opt(key).unwrap_or(0.0)
    }

    fn set(&mut self, key: &str, value: f64) {
        set_skill_data(self.db, key, value);
    }

    fn base(&self, name: &str) -> f64 {
        self.db.sum(ModType::Base, &[name], self.cfg)
    }

    /// Increased modifiers as a fraction.
    fn inc(&self, names: &[&str]) -> f64 {
        self.db.sum(ModType::Inc, names, self.cfg) / 100.0
    }

    fn more(&self, name: &str) -> f64 {
        self.db.more(&[name], self.cfg)
    }

    fn flag(&self, name: &str) -> bool {
        self.db.flag(&[name], self.cfg)
    }

    fn add(&mut self, name: &str, mod_type: ModType, value: f64) {
        self.add_tagged(name, mod_type, value, None);
    }

    fn add_tagged(&mut self, name: &str, mod_type: ModType, value: f64, tag: Option<ModTag>) {
        let mut added = Mod::number(name, mod_type, value)
            .with_source(&format!("Skill:{}", self.skill.skill.id));
        added.tags.extend(tag);
        self.db.add_mod(added);
    }

    fn multiplier(&self, name: &str) -> f64 {
        self.db.get_multiplier(name, self.cfg)
    }

    /// Multiplies `skillData.dpsMultiplier`.
    fn scale_dps(&mut self, multiplier: f64) {
        let scaled = self.data_opt("dpsMultiplier").unwrap_or(1.0) * multiplier;
        self.set("dpsMultiplier", scaled);
    }

    /// Multiplies `skillData.dpsMultiplier` and shows the multiplier (`SkillDPSMultiplier`).
    fn scale_shown_dps(&mut self, multiplier: f64) {
        self.scale_dps(multiplier);
        let shown = self.out.stats.get("SkillDPSMultiplier").copied();
        self.out
            .set("SkillDPSMultiplier", shown.unwrap_or(1.0) * multiplier);
    }

    /// A pool of the totem, or of the player (`Life`, `Mana`, or `EnergyShield`).
    fn pool(&self, name: &str) -> f64 {
        if self.skill.has_flag("totem") {
            return self.out.stat(&format!("Totem{name}"));
        }
        self.player_pool(name)
    }

    fn player_pool(&self, name: &str) -> f64 {
        let stats = &self.env.db.state.stats;
        let own = self.out.stats.get(name).or_else(|| stats.get(name));
        own.copied().unwrap_or(0.0)
    }

    /// Radius of the enemy.
    fn enemy_radius(&self) -> f64 {
        let fixed = self
            .db
            .override_val(&["EnemyRadius"], self.cfg)
            .and_then(|value| value.as_number());
        fixed.unwrap_or_else(|| self.base("EnemyRadius"))
    }

    /// Projectiles hit one after the other, so their count already multiplies the damage.
    fn has_sequential_projectiles(&self) -> bool {
        self.flag("SequentialProjectiles")
            && ![
                "OneShotProj",
                "NoAdditionalProjectiles",
                "SingleProjectile",
                "TriggeredBySnipe",
            ]
            .iter()
            .any(|name| self.flag(name))
    }
}

/// Runs the `initialFunc` and the `preSkillTypeFunc` of the skill.
pub(super) fn pre_skill_type(func: &mut SkillFunc<'_, '_>) {
    match func.id() {
        "RageVortex" => scaling::rage_vortex(func),
        "Cyclone" | "CycloneAltX" | "VaalCyclone" => scaling::melee_range(func),
        "BloodSacramentUnique" => base_damage::blood_sacrament(func),
        _ => {}
    }
    if skill_data_flag(func.db, func.cfg, "arrowSpeedAppliesToAreaOfEffect") {
        scaling::arrow_speed_to_area(func);
    }
}

/// Applies the rules of supports that change the speed of the skill.
pub(super) fn before_speed(func: &mut SkillFunc<'_, '_>) {
    supports::momentum(func);
    unleash(func);
}

/// Runs the `preDamageFunc` of the skill.
pub(super) fn pre_damage(func: &mut SkillFunc<'_, '_>) {
    brands::set_attached(func);
    supports::projectile_distance(func);
    supports::repeats(func);
    let handled = hit_time::apply(func)
        || traps::apply(func)
        || area_overlap::apply(func)
        || explosion::apply(func)
        || base_damage::apply(func)
        || projectiles::apply(func);
    if !handled {
        scaling::apply(func);
    }
    let ruthless = RuthlessBlows::new(func.env, func.db, func.cfg).dps_share(func.env);
    func.scale_dps(ruthless);
    stages::set_sustainable(func);
    base_damage::sacrificial_zeal(func);
    base_damage::sacrifice_life(func);
    base_damage::explode_corpse(func);
}

/// Runs the rules that need the speed and the hit chance of the skill.
pub(super) fn after_speed(func: &mut SkillFunc<'_, '_>) {
    if func.id() == "ExplosiveArrow" {
        stages::explosive_arrow(func);
    }
}

/// Runs the `postCritFunc` of the skill.
pub(super) fn post_crit(func: &mut SkillFunc<'_, '_>) {
    if func.id().starts_with("KineticFusillade") {
        projectiles::kinetic_fusillade_rate(func);
    }
}
