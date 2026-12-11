//! The socket group of the Thorns skill, which upstream adds to a build that has thorns damage.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{ModDB, ModFlags, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use crate::calc::damage::TYPES;
use crate::calc::skill::{active_skill_set, gem_effects};

const SOURCE: &str = "Thorns";

/// Whether `name` is an added damage modifier, for example `PhysicalMin`.
fn is_added_damage(name: &str) -> bool {
    ["Min", "Max"].iter().any(|bound| {
        name.strip_suffix(bound)
            .is_some_and(|kind| TYPES.contains(&kind))
    })
}

/// Whether the player has thorns damage, also when its conditions are not met
/// (`modDBHasThornsDamage`).
fn has_thorns_damage(db: &ModDB<'_>) -> bool {
    let mut found = false;
    for name in TYPES
        .iter()
        .flat_map(|kind| [format!("{kind}Min"), format!("{kind}Max")])
    {
        db.visit_mods(&name, &mut |modifier| {
            found |=
                modifier.mod_type == ModType::Base && modifier.flags.intersects(ModFlags::THORNS);
        });
    }
    found
}

/// Whether a skill gives thorns damage as a buff (`grantsThornsDamage` upstream).
fn grants_thorns_damage(skill: &SkillDef, constants: &Poe2Constants) -> bool {
    let is_thorns = |template: &StatModTemplate| {
        template.mod_type == "BASE"
            && is_added_damage(&template.name)
            && ModFlags::from_bits(u64::from(template.flags)).intersects(ModFlags::THORNS)
    };
    skill.stat_sets.iter().any(|set| {
        let constant = set.constant_stats.iter().map(|stat| &stat.key);
        set.stat_keys
            .iter()
            .chain(constant)
            .filter_map(|key| {
                set.stat_map
                    .get(key)
                    .or_else(|| constants.skill_stat_map.get(key))
            })
            .any(|mapping| {
                let groups = mapping.groups.iter().flat_map(|group| &group.mods);
                mapping.mods.iter().chain(groups).any(is_thorns)
            })
    })
}

/// Returns a copy of `doc` where the Thorns socket groups have no gems, when neither the player nor
/// a gem of the build has thorns damage (`CalcSetup.lua:2079-2108`). `None` when `doc` stays.
pub(in crate::calc) fn without_unused_thorns(
    doc: &BuildDocument,
    db: &ModDB<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Option<BuildDocument> {
    let is_thorns = |group: &SkillGroup| group.source.as_deref() == Some(SOURCE);
    let groups = active_skill_set(doc).map_or(&[][..], |set| set.groups.as_slice());
    if !groups.iter().any(is_thorns) {
        return None;
    }
    let grants = |gem: &GemSpec| {
        gem_effects(data, gem)
            .into_iter()
            .any(|skill| grants_thorns_damage(skill, constants))
    };
    let used = has_thorns_damage(db)
        || groups
            .iter()
            .filter(|group| group.enabled && !is_thorns(group))
            .flat_map(|group| &group.gems)
            .any(|gem| gem.enabled && grants(gem));
    if used {
        return None;
    }
    let mut doc = doc.clone();
    for group in doc.skill_sets.iter_mut().flat_map(|set| &mut set.groups) {
        if is_thorns(group) {
            group.gems.clear();
        }
    }
    Some(doc)
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{Mod, ModDB, ModFlags, ModStore, ModTag, ModType};
    use pob_data_gen::game_data::GameDataBundle;
    use serde_json::{Value, json};

    use super::without_unused_thorns;

    /// Whether the Thorns group of a build keeps its skill. `stat` is a stat of the other skill.
    fn keeps_thorns(player_mod: Mod, stat: &str) -> Result<bool, String> {
        let template = |name: &str, flags: u64| {
            json!({ "mods": [{ "name": name, "mod_type": "BASE", "value": null, "flags": flags,
                               "keyword_flags": 0, "tags": [] }],
                    "groups": [], "div": null, "mult": null, "value": null, "base": null,
                    "skill_flag": null })
        };
        let skill: Value = json!({
            "id": "Plating", "name": "Plating", "is_support": false, "cast_time": 1.0,
            "base_effectiveness": null, "incremental_effectiveness": null,
            "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
            "add_skill_types": [], "exclude_skill_types": [], "levels": [],
            "quality_stats": [], "alt_quality_stats": [],
            "stat_sets": [{
                "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
                "base_flags": [], "stat_keys": [stat], "constant_stats": [], "levels": [],
                "stat_map": {
                    "thorns": template("PhysicalMin", ModFlags::THORNS.bits()),
                    "added": template("PhysicalMin", 0)
                }
            }]
        });
        let tables = json!({ "game": "poe2", "upstream_commit": "t", "skills": [skill] });
        let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(tables))
            .map_err(|e| e.to_string())?;
        let xml = r#"<PathOfBuilding2><Build level="1" className="Witch" mainSocketGroup="1"/><Skills>
            <Skill enabled="true"><Gem skillId="Plating" nameSpec="Plating" enabled="true"/></Skill>
            <Skill enabled="true" source="Thorns"><Gem skillId="ThornsPlayer" nameSpec="Thorns" enabled="true"/></Skill>
            </Skills></PathOfBuilding2>"#;
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let mut db = ModDB::new();
        db.add_mod(player_mod);
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let changed = without_unused_thorns(&doc, &db, &data, &constants);
        if let Some(changed) = &changed {
            let groups = &changed.skill_sets[0].groups;
            assert_eq!(groups.len(), 2);
            assert_eq!(groups[0].gems.len(), 1);
            assert_eq!(groups[1].gems.len(), 0);
        }
        Ok(changed.is_none())
    }

    #[test]
    fn thorns_skill_needs_thorns_damage() -> Result<(), String> {
        let other = || Mod::number("Life", ModType::Base, 1.0);
        let thorns = |name: &str, kind| Mod::number(name, kind, 5.0).with_flags(ModFlags::THORNS);
        assert!(!keeps_thorns(other(), "added")?);
        assert!(!keeps_thorns(
            Mod::number("FireMin", ModType::Base, 5.0),
            "added"
        )?);
        assert!(!keeps_thorns(thorns("Damage", ModType::Inc), "added")?);
        // Thorns damage counts also when its condition is not met.
        let conditional = thorns("FireMax", ModType::Base).with_tag(ModTag::condition("Absent"));
        assert!(keeps_thorns(conditional, "added")?);
        assert!(keeps_thorns(other(), "thorns")?);
        Ok(())
    }
}
