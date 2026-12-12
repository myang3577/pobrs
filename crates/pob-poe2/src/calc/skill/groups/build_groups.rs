//! The socket groups that the build keeps for the skills that passives and items grant.

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;

use super::{with_explode_group, with_item_groups, with_thorns, with_tree_groups};
use crate::calc::Poe2GameData;
use crate::calc::setup::{passives_have_flag, weapon_sets};
use crate::calc::skill::active_skill_set;

/// Returns `doc` with the socket groups that the calculation uses: one group for each skill that
/// a passive, an item, or the default attack of a weapon grants, in this order, then the group of
/// the explosions of killed enemies and the Thorns group, without the groups whose skill nothing
/// grants any more. Upstream keeps these changes in
/// the build (`CalcSetup.lua:1890-2152`). `None` when no group changes.
///
/// Upstream calculates the build again before it shows the result. That pass replaces the groups
/// whose slot the first pass cleared, after the Thorns group.
#[must_use]
pub fn with_granted_groups(doc: &BuildDocument, game: &Poe2GameData<'_>) -> Option<BuildDocument> {
    let clamped = with_main_group_in_list(doc);
    let doc = clamped.as_ref().unwrap_or(doc);
    let (_, env) = weapon_sets::resolve(doc, *game, CalcMode::Effective);
    let with_tree = with_tree_groups(doc, &env, game.tree, game.data);
    let doc = with_tree.as_ref().unwrap_or(doc);
    let has_flag = |name: &str| passives_have_flag(doc, *game, name);
    let first = with_item_groups(doc, game.data, has_flag).map(|granted| granted.doc);
    let doc = first.as_ref().unwrap_or(doc);
    let with_explode = with_explode_group(doc, &env.db, game.data);
    let doc = with_explode.as_ref().unwrap_or(doc);
    let with_thorns = with_thorns(doc, &env.db, game.data, game.constants);
    let doc = with_thorns.as_ref().unwrap_or(doc);
    let second = with_item_groups(doc, game.data, has_flag).map(|granted| granted.doc);
    let doc = second.as_ref().unwrap_or(doc);
    with_main_group_in_list(doc)
        .or(second)
        .or(with_thorns)
        .or(with_explode)
        .or(first)
        .or(with_tree)
        .or(clamped)
}

/// `doc` with a main group number that is at most the number of groups, as upstream keeps it
/// (`CalcSetup.lua:1083-1086`). `None` when the number is in the list.
fn with_main_group_in_list(doc: &BuildDocument) -> Option<BuildDocument> {
    let count = active_skill_set(doc).map_or(0, |set| set.groups.len());
    let last = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
    (doc.meta.main_socket_group > last).then(|| {
        let mut doc = doc.clone();
        doc.meta.main_socket_group = last;
        doc
    })
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use serde_json::json;

    use super::with_granted_groups;
    use crate::calc::Poe2GameData;
    use crate::calc::skill::groups::tests::skill_entry;
    use crate::calc::tests::{constants, game_data, ranger_tree};

    #[test]
    fn the_number_of_a_removed_last_main_group_counts_the_thorns_group() -> Result<(), String> {
        let skills = [
            skill_entry("Shot", "Shot", 1),
            skill_entry("ThornsPlayer", "Thorns", 1),
        ];
        let data = game_data(
            &json!({ "game": "poe2", "upstream_commit": "t", "skills": skills }).to_string(),
        )?;
        let tree = ranger_tree(&[])?;
        let constants = constants()?;
        let game = Poe2GameData {
            tree: &tree,
            data: &data,
            constants: &constants,
        };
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
        let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
        // The stale main group goes and keeps its number. Upstream limits the number after it
        // adds the Thorns group (`CalcSetup.lua:2149`, `:2159`), so it selects the Thorns group.
        let synced = with_granted_groups(&doc, &game).ok_or("no group changes")?;
        let sources: Vec<_> = synced.skill_sets[0]
            .groups
            .iter()
            .map(|group| group.source.as_deref())
            .collect();
        assert_eq!(sources, [None, Some("Thorns")]);
        assert_eq!(synced.meta.main_socket_group, 2);
        Ok(())
    }
}
