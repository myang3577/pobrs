//! A minion that deals 101.5 DPS, and the builds that summon it.

use pob_core::build_xml::BuildDocument;
use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::constants::{MonsterTable, Poe1Constants, Poe1MonsterConstants};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, Poe1GameData, calculate_build, calculate_request};
use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, eval_main};
use crate::calc::skill_fixtures::make_gem_def;
use crate::{Node, Spec, build_xml, constants, data, stat_map, stat_set, tree};

pub(super) const SUMMON_GROUP: &str = "<Skill enabled=\"true\" includeInFullDPS=\"true\" mainActiveSkill=\"1\" \
     slot=\"\"><Gem nameSpec=\"SummonTestMinion\" skillId=\"SummonTestMinion\" level=\"1\" \
     quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

pub(super) const ZERO_ENEMY_MITIGATION: [&str; 2] = [
    r#"<Input name="enemyArmour" number="0"/>"#,
    r#"<Input name="enemyPhysicalReduction" number="0"/>"#,
];

pub(super) fn minion_constants() -> Result<Poe1Constants, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let flat = MonsterTable::try_from(vec![100.0])?;
    consts.monster_tables.ally_damage = flat.clone();
    consts.monster_tables.ally_life = flat.clone();
    consts.monster_tables.armor = flat.clone();
    consts.monster_tables.evasion = flat;
    consts.monster = Poe1MonsterConstants {
        base_critical_strike_multiplier: 130.0,
        critical_ailment_dot_multiplier: 0.0,
        bleeding_damage_final: 0.0,
        ignite_damage_final: 0.0,
        poison_damage_final: 0.0,
        critical_strike_chance_per_power_charge: 200.0,
        base_attack_speed_per_frenzy_charge: 15.0,
        base_cast_speed_per_frenzy_charge: 15.0,
        damage_final_per_frenzy_charge: 4.0,
        physical_damage_reduction_per_endurance_charge: 15.0,
        elemental_damage_reduction_per_endurance_charge: 15.0,
        base_max_fortification: 20.0,
        base_number_of_traps_allowed: 3.0,
        base_number_of_remote_mines_allowed: 5.0,
        base_total_number_of_sigils_allowed: 3.0,
        impaled_debuff_number_of_reflected_hits: 5.0,
    };
    Ok(consts)
}

pub(super) fn minion_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut val = serde_json::to_value(data()?)?;
    val["bases"].as_array_mut().ok_or("bases")?.push(json!({
        "implicit_mod_types": [],
        "name": "Crimson Jewel", "base_id": null, "item_type": "Jewel", "sub_type": null,
        "socket_limit": null, "tags": [], "implicit": null, "req_level": 1, "req_str": 0,
        "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null,
        "flask": null, "charm": null, "tincture": null
    }));
    val["minions"] = json!({
        "TestMinion": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [],
            "name": "Test Minion", "life": 2.0, "damage": 1.0, "damage_spread": 0.0,
            "attack_time": 1.0, "skill_list": ["MinionStrike"], "mod_list": []
        }
    });
    let skills = val["skills"].as_array_mut().ok_or("skills")?;
    skills.push(pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "MinionStrike", "name": "MinionStrike", "is_support": false, "cast_time": 1.0,
        "skill_types": ["Attack", "Melee"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "base_multiplier": 1.0,
                    "cost": {}, "reservation": {}}],
        "stat_sets": [{"base_flags": ["attack", "melee"], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}]
    })));
    skills.push(pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "SummonTestMinion", "name": "SummonTestMinion", "is_support": false,
        "cast_time": 0.75, "skill_types": ["Spell", "Minion", "CreatesMinion"],
        "minion_list": ["TestMinion"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {}}],
        "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}]
    })));
    val["gems"].as_array_mut().ok_or("gems")?.push(json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": "GemSummonTestMinion", "game_id": "GemSummonTestMinion", "name": "SummonTestMinion",
        "granted_effect_id": "SummonTestMinion", "secondary_granted_effect_id": null,
        "tags": ["minion", "spell"], "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": false
    }));
    Ok(serde_json::from_value(val)?)
}

pub(super) fn eval_minion(
    bundle: &GameDataBundle,
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    eval_main(bundle, &minion_constants()?, spec, nodes)
}

/// Game data with the minion `TestMinion`, which tests change.
pub(super) struct World {
    data: Value,
    pub(super) constants: Poe1Constants,
}

impl World {
    pub(super) fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let mut constants = minion_constants()?;
        constants.monster_tables.life = vec![50.0].try_into()?;
        constants.monster_tables.life_alt_1 = vec![70.0].try_into()?;
        constants.monster_tables.damage = vec![40.0].try_into()?;
        Ok(Self {
            data: serde_json::to_value(minion_data()?)?,
            constants,
        })
    }

    /// Adds the fields `fields` to a copy of the minion `TestMinion`, which gets the id `id`.
    pub(super) fn minion(&mut self, id: &str, fields: Value) {
        let mut minion = self.data["minions"]["TestMinion"].clone();
        set_fields(&mut minion, fields);
        self.data["minions"][id] = minion;
    }

    /// Sets the fields `fields` of the skill `id`. A new skill is a copy of `MinionStrike`, and
    /// has a gem.
    pub(super) fn skill(&mut self, id: &str, fields: Value) {
        let Some(skills) = self.data["skills"].as_array_mut() else {
            return;
        };
        if let Some(skill) = skills.iter_mut().find(|skill| skill["id"] == id) {
            return set_fields(skill, fields);
        }
        let Some(strike) = skills.iter().find(|skill| skill["id"] == "MinionStrike") else {
            return;
        };
        let mut skill = strike.clone();
        set_fields(&mut skill, json!({"id": id, "name": id}));
        set_fields(&mut skill, fields);
        let is_support = skill["is_support"] == true;
        skills.push(skill);
        if let Some(gems) = self.data["gems"].as_array_mut() {
            gems.push(make_gem_def(id, is_support));
        }
    }

    /// Gives the minion `minion` the skill `MinionCry` with the skill data `data`, which gives
    /// `given`.
    pub(super) fn with_cry(&mut self, minion: &str, data: &[&str], given: Value) {
        let data: Vec<Value> = data
            .iter()
            .map(|key| skill_data(key, &json!(true)))
            .collect();
        self.skill(
            "MinionCry",
            json!({"skill_types": ["Buff"], "base_mods": data, "stat_sets": stat_sets(&[], given)}),
        );
        self.minion(minion, json!({"skill_list": ["MinionStrike", "MinionCry"]}));
    }

    /// Adds the skill `id`, which raises the specters of the build.
    pub(super) fn raise_specter_skill(&mut self, id: &str) {
        self.skill(
            id,
            json!({"skill_types": ["Spell", "Minion", "CreatesMinion"],
                "stat_sets": [{"base_flags": ["spell", "minion", "spectre"], "stat_map": {},
                    "stat_keys": [], "constant_stats": [], "levels": []}]}),
        );
    }

    /// Gives the gem of the skill `id` the second skill `secondary`.
    pub(super) fn secondary_skill(&mut self, id: &str, secondary: &str) {
        let Some(gems) = self.data["gems"].as_array_mut() else {
            return;
        };
        if let Some(gem) = gems.iter_mut().find(|gem| gem["granted_effect_id"] == id) {
            gem["secondary_granted_effect_id"] = json!(secondary);
        }
    }

    pub(super) fn base(&mut self, base: Value) {
        if let Some(bases) = self.data["bases"].as_array_mut() {
            bases.push(base);
        }
    }

    /// Calculates the build `spec` after the change `edit` of its document.
    pub(super) fn run_edited(
        &self,
        spec: &Spec<'_>,
        nodes: &[Node],
        edit: impl FnOnce(&mut BuildDocument),
    ) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
        let data: GameDataBundle = serde_json::from_value(self.data.clone())?;
        let mut doc = build_xml(spec)?;
        edit(&mut doc);
        Ok(calculate_build(
            &doc,
            &tree(nodes)?,
            &data,
            &self.constants,
            crate::parser(),
        )?)
    }

    /// Calculates the build `spec` for the Calcs tab, which records the breakdowns.
    pub(super) fn calcs(
        &self,
        spec: &Spec<'_>,
        nodes: &[Node],
    ) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
        let data: GameDataBundle = serde_json::from_value(self.data.clone())?;
        let game = Poe1GameData {
            tree: &tree(nodes)?,
            data: &data,
            constants: &self.constants,
            parser: crate::parser(),
        };
        let request = CalcRequest {
            purpose: CalcPurpose::Calcs,
            ..CalcRequest::default()
        };
        Ok(calculate_request(&build_xml(spec)?, &game, &request)?.output)
    }

    /// Calculates a build with the skill groups `groups` against an enemy without mitigation.
    pub(super) fn run(&self, groups: &str) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
        let spec = Spec {
            groups,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        };
        self.run_edited(&spec, &[START_NODE], |_| {})
    }
}

fn set_fields(object: &mut Value, fields: Value) {
    if let (Value::Object(object), Value::Object(fields)) = (object, fields) {
        object.extend(fields);
    }
}

/// A skill group with one gem `id`, with the XML attributes `attrs`, and the gems `others`.
pub(super) fn group(id: &str, attrs: &str, others: &str) -> String {
    format!(
        "<Skill enabled=\"true\" includeInFullDPS=\"true\" mainActiveSkill=\"1\" slot=\"\">{}{others}</Skill>",
        gem(id, attrs)
    )
}

pub(super) fn gem(id: &str, attrs: &str) -> String {
    format!(
        "<Gem nameSpec=\"{id}\" skillId=\"{id}\" level=\"1\" quality=\"0\" enabled=\"true\" \
         count=\"1\" enableGlobal1=\"true\" {attrs}/>"
    )
}

/// A modifier without flags.
pub(super) fn modifier(name: &str, mod_type: &str, value: &Value, tags: &Value) -> Value {
    let mut given = stat_map(name, mod_type, value)["mods"][0].take();
    given["tags"] = tags.clone();
    given
}

/// The modifier that sets the skill data `key`.
pub(super) fn skill_data(key: &str, value: &Value) -> Value {
    modifier(
        "SkillData",
        "LIST",
        &json!({"key": key, "value": value}),
        &json!([]),
    )
}

/// Stat sets with the skill flags `flags` and one stat, which gives the modifier `given`.
pub(super) fn stat_sets(flags: &[&str], mut given: Value) -> Value {
    let value = given["value"].take().as_f64().unwrap_or_default();
    let mut sets = stat_set("test_stat", [value; 2]);
    sets[0]["base_flags"] = json!(flags);
    let mut mapping = stat_map("", "", &Value::Null);
    mapping["mods"] = json!([given]);
    sets[0]["stat_map"] = json!({"test_stat": mapping});
    sets
}
