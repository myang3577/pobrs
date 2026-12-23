//! The socket groups that the build keeps for the skills that passives and items grant.

use std::borrow::Cow;

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::stats::with_valid_stat_sets;
use super::tree::tree_skills;
use super::{GrantedGroups, active_set_index};
use crate::calc::setup::{
    Env, active_item_set, passives_have_flag, resolve_character, weapon_sets,
};
use crate::calc::skill::{self, active_skill_set, with_known_gems, with_valid_gem_levels};
use crate::calc::{CalcError, Poe2GameData};

/// Most passes that [`with_granted_groups_of`] makes. A pass can clear the slot of a group, so the
/// next pass replaces the group; then the groups stay as they are.
const MAX_PASSES: usize = 4;

/// Returns `doc` with the socket groups that the calculation uses: one group for each skill that
/// a passive, an item, or the default attack of a weapon grants, in this order, then the group of
/// the explosions of killed enemies and the Thorns group, without the groups whose skill nothing
/// grants any more. Upstream keeps these changes in the build (`CalcSetup.lua:1890-2152`). Each
/// gem first gets a level that its skill has, as upstream sets it when it reads a group. `None`
/// when no group or level changes.
/// # Errors
///
/// Returns an error when `doc` is not a `PoE` 2 build or its class cannot be found in the passive
/// tree and character table.
pub fn with_granted_groups(
    doc: &BuildDocument,
    game: &Poe2GameData<'_>,
) -> Result<Option<BuildDocument>, CalcError> {
    let character = resolve_character(doc, game.tree, game.constants)?;
    let known = with_known_gems(doc, game.data);
    let doc = known.as_ref().unwrap_or(doc);
    let valid = with_valid_gem_levels(doc, game.data);
    let doc = valid.as_ref().unwrap_or(doc);
    let clamped = with_main_group_in_list(doc);
    let doc = clamped.as_ref().unwrap_or(doc);
    let (_, env) = weapon_sets::resolve(doc, *game, character, CalcMode::Effective);
    let granted = with_granted_groups_of(doc, &env, game);
    Ok(
        with_valid_stat_sets(granted.as_ref().unwrap_or(doc), &env, game)
            .or(granted)
            .or(clamped)
            .or(valid)
            .or(known),
    )
}

/// [`with_granted_groups`] of a build whose main group number is in the list, with `env`, the
/// environment of its weapon set. The groups do not depend on the calculation mode of `env`.
///
/// Upstream calculates a build more than once after each change, so the groups are those that one
/// more pass keeps. A pass replaces the groups whose slot the pass before cleared.
pub(in crate::calc) fn with_granted_groups_of(
    doc: &BuildDocument,
    env: &Env<'_>,
    game: &Poe2GameData<'_>,
) -> Option<BuildDocument> {
    let mut result = granted_groups_pass(doc, env, game)?;
    for _ in 1..MAX_PASSES {
        match granted_groups_pass(&result, env, game) {
            Some(next) => result = next,
            None => break,
        }
    }
    Some(with_main_group_in_list(&result).unwrap_or(result))
}

/// One calculation of upstream: it gives the granted skills their groups, then removes the
/// granted groups that no skill has (`CalcSetup.lua:2132-2152`).
fn granted_groups_pass(
    doc: &BuildDocument,
    env: &Env<'_>,
    game: &Poe2GameData<'_>,
) -> Option<BuildDocument> {
    let set_index = active_set_index(doc)?;
    let original = &doc.skill_sets[set_index].groups;
    let mut list = GrantedGroups::new(doc, set_index);
    list.grant_tree_skills(&tree_skills(env, game.data));
    let weapon_set_count = game.constants.character.weapon_set_count(
        active_item_set(doc).is_some_and(|set| set.weapon_set == 3),
        env.has_flag("AdditionalWeaponSet"),
    );
    let has_flag = |name: &str| {
        if name == "AdditionalWeaponSet" {
            env.has_flag(name)
        } else {
            passives_have_flag(doc, *game, name)
        }
    };
    let tables = (game.data, game.constants, game.parser);
    list.grant_item_skills(doc, original, tables, weapon_set_count, &has_flag);
    list.grant_explosions(env, game.data);
    list.grant_thorns(&env.db, game.data, game.constants);
    list.remove_unmarked(|group| group.source.is_some());
    list.into_doc(doc, set_index)
}

/// `doc` with a main group number that is at most the number of groups, as upstream keeps it
/// (`CalcSetup.lua:1083-1086`). `None` when the number is in the list.
pub(in crate::calc) fn with_main_group_in_list(doc: &BuildDocument) -> Option<BuildDocument> {
    let count = active_skill_set(doc).map_or(0, |set| set.groups.len());
    let last = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
    (doc.meta.main_socket_group > last).then(|| {
        let mut doc = doc.clone();
        doc.meta.main_socket_group = last;
        doc
    })
}

/// Returns `doc` with the gems that the modifiers of `env` change.
pub(in crate::calc) fn with_changed_gems<'a>(
    doc: &'a BuildDocument,
    env: &Env<'_>,
    game: Poe2GameData<'_>,
) -> Cow<'a, BuildDocument> {
    // Adoption resets the gem quality, so the global quality bonus must come after it.
    let quality = env
        .db
        .sum(ModType::Base, &["ActiveGemQuality"], &EvalConfig::default());
    let mut result = Cow::Borrowed(doc);
    if let Some(changed) = skill::with_usable_item_levels(&result, env, game.data) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_tree_groups(&result, env, game.data) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_global_quality(&result, game.data, quality) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::without_granted_corruption(&result) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_thorns(&result, &env.db, game.data, game.constants) {
        result = Cow::Owned(changed);
    }
    result
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use serde_json::json;

    use super::with_granted_groups;
    use crate::calc::Poe2GameData;
    use crate::calc::skill::groups::tests::skill_entry;
    use crate::calc::tests::{constants, game_data, ranger_tree};

    fn sync_with_skills(
        skills: &[serde_json::Value],
        xml: &str,
    ) -> Result<(BuildDocument, Option<BuildDocument>), String> {
        let data = game_data(
            &json!({ "game": "poe2", "upstream_commit": "t", "skills": skills }).to_string(),
        )?;
        let tree = ranger_tree(&[])?;
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
        let game = Poe2GameData::new(&tree, &data, &constants, &parser);
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let synced = with_granted_groups(&doc, &game)
            .map_err(|e| e.to_string())?
            .ok_or("no group changes")?;
        let again = with_granted_groups(&synced, &game).map_err(|e| e.to_string())?;
        Ok((synced, again))
    }

    #[test]
    fn the_number_of_a_removed_last_main_group_counts_the_thorns_group() -> Result<(), String> {
        let skills = [
            skill_entry("Shot", "Shot", 1),
            skill_entry("ThornsPlayer", "Thorns", 1),
        ];
        let shot = r#"<Gem nameSpec="Shot" skillId="Shot" level="1" enabled="true"/>"#;
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Ranger" mainSocketGroup="2"/>
            <Tree activeSpec="1"><Spec classId="2" nodes=""/></Tree>
            <Skills><Skill enabled="true">{shot}</Skill>
            <Skill enabled="true" slot="Weapon 1" source="Item:9:Withered Wand">{shot}</Skill></Skills>
            <Config activeConfigSet="1"><ConfigSet id="1">
            <Input name="customMods" string="5 to 10 Physical Thorns damage"/></ConfigSet></Config>
            </PathOfBuilding2>"#
        );
        // The stale main group goes and keeps its number. Upstream limits the number after it
        // adds the Thorns group (`CalcSetup.lua:2149`, `:2159`), so it selects the Thorns group.
        let (synced, _) = sync_with_skills(&skills, &xml)?;
        let sources: Vec<_> = synced.skill_sets[0]
            .groups
            .iter()
            .map(|group| group.source.as_deref())
            .collect();
        assert_eq!(sources, [None, Some("Thorns")]);
        assert_eq!(synced.meta.main_socket_group, 2);
        Ok(())
    }

    #[test]
    fn granted_group_with_unknown_gem_id_is_replaced_without_shifting_main() -> Result<(), String> {
        let mut barrier = skill_entry("BloodbarrierPlayer", "Bloodbarrier", 1);
        barrier["origin"] = json!("item");
        let skills = [
            skill_entry("Shot", "Shot", 1),
            skill_entry("Spectre", "Spectre", 1),
            barrier,
        ];
        let xml = r#"<PathOfBuilding2><Build level="1" className="Ranger" mainSocketGroup="2"/>
            <Tree activeSpec="1"><Spec classId="2" nodes=""/></Tree>
            <Items activeItemSet="1"><Item id="1">
Rarity: UNIQUE
Bloodbarrier
Iron Buckler
Implicits: 0
Inflict Corrupted Blood for 5 seconds on Block, dealing 50% of your maximum Life as Physical damage per second
            </Item><ItemSet id="1"><Slot name="Weapon 2" itemId="1"/></ItemSet></Items>
            <Skills><Skill enabled="true"><Gem nameSpec="Shot" skillId="Shot" level="1" enabled="true"/></Skill>
            <Skill enabled="true" slot="Weapon 2" source="Item:1:Bloodbarrier, Iron Buckler">
                <Gem nameSpec="Bloodbarrier" gemId="Metadata/Items/Gem/SkillGemBloodbarrier" skillId="BloodbarrierPlayer" level="1" enabled="true"/></Skill>
            <Skill enabled="true"><Gem nameSpec="Spectre" skillId="Spectre" level="1" enabled="true"/></Skill></Skills>
            </PathOfBuilding2>"#;
        let (synced, again) = sync_with_skills(&skills, xml)?;
        // Upstream drops the stale Bloodbarrier group whose gemId is unknown and appends the
        // replacement after Specter, matching what a full calculation does so a second sync is a
        // no-op.
        assert_eq!(synced.meta.main_socket_group, 2);
        assert!(again.is_none());
        let first_ids: Vec<_> = synced.skill_sets[0]
            .groups
            .iter()
            .map(|group| group.gems[0].skill_id.as_deref())
            .collect();
        assert_eq!(
            first_ids,
            [Some("Shot"), Some("Spectre"), Some("BloodbarrierPlayer")]
        );
        Ok(())
    }
}
