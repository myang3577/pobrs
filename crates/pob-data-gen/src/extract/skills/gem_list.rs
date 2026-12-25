//! The gem rows and shared gem fields extracted by both games.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::dat::{Dat, Row};
use crate::extract::descriptions::csd_line::escape_ggg_string;

use crate::game_data::{GemDef, GemListing};

/// Gems whose name keeps " Support", to fix name collisions such as Barrage (`fullNameGems`).
const FULL_NAME_GEMS: [&str; 1] = ["Metadata/Items/Gems/SupportGemBarrage"];
/// Start of the name of a gem that is not released ("do not translate"), such as `[DNT] Soul Link`
/// and `[DNT-UNUSED] Axe Chop`.
const NOT_RELEASED: &str = "[DNT";

/// The state of a whole skill export: the gem effects that a `#skill` exports, and the names of
/// the gem effects that the gems use (`gems`, `trueGemNames`).
#[derive(Default)]
pub(super) struct ExportedGems {
    pub(super) effects: BTreeSet<String>,
    pub(super) true_names: HashMap<String, String>,
}

impl ExportedGems {
    /// The skill gem whose variant column `variants` lists `gem_effect`, as the `#skill` loop
    /// finds it. It records the name of the gem effect for the gem list.
    pub(super) fn find_skill_gem<'a>(
        &mut self,
        dat: &'a Dat,
        gem_effect: Row<'_>,
        variants: &str,
    ) -> Result<Option<Row<'a>>, String> {
        let id = gem_effect.str("Id")?;
        for gem in dat.rows("SkillGems")? {
            let listed = gem
                .links(variants, "GemEffects")?
                .iter()
                .map(|variant| variant.str("Id"))
                .collect::<Result<Vec<_>, _>>()?;
            if listed.contains(&id) {
                self.record_true_name(dat, id)?;
                return Ok(Some(gem));
            }
        }
        Ok(None)
    }

    fn record_true_name(&mut self, dat: &Dat, id: String) -> Result<(), String> {
        let named = dat
            .row_by_str("GemEffects", "Id", &id)?
            .ok_or_else(|| format!("no GemEffects row {id}"))?;
        let name = named.str("Name")?;
        if !name.is_empty() {
            self.true_names.insert(id, name);
        }
        Ok(())
    }

    /// The name that a `#skill` found for a gem effect.
    pub(super) fn true_name(&self, gem_effect: Option<Row<'_>>) -> Result<Option<String>, String> {
        Ok(gem_effect
            .map(|effect| effect.str("Id"))
            .transpose()?
            .and_then(|id| self.true_names.get(&id).cloned()))
    }

    /// The name of a gem as the gem list writes it.
    pub(super) fn gem_name(&self, base: Row<'_>, gem_effect_id: &str) -> Result<String, String> {
        let name = base.str("Name")?;
        Ok(if FULL_NAME_GEMS.contains(&base.str("Id")?.as_str()) {
            name
        } else if let Some(true_name) = self.true_names.get(gem_effect_id) {
            true_name.clone()
        } else {
            name.replace(" Support", "")
        })
    }
}

/// The name of a support gem's skill: its base item name without " Support".
pub(super) fn support_name(base: Row<'_>) -> Result<String, String> {
    let name = base.str("Name")?;
    Ok(if FULL_NAME_GEMS.contains(&base.str("Id")?.as_str()) {
        name
    } else {
        name.replace(" Support", "")
    })
}

/// The base item of a skill gem.
pub(super) fn base_item(skill_gem: Row<'_>) -> Result<Row<'_>, String> {
    skill_gem
        .link("BaseItemType", "BaseItemTypes")?
        .ok_or_else(|| "a skill gem has no BaseItemType".to_owned())
}

/// The `ItemExperiencePerLevel` rows of a gem's level progression.
pub(super) fn progression_levels<'a>(
    dat: &'a Dat,
    skill_gem: Row<'_>,
) -> Result<Vec<Row<'a>>, String> {
    let progression = skill_gem
        .link("GemLevelProgression", "ItemExperienceTypes")?
        .ok_or("a skill gem has no GemLevelProgression")?;
    dat.row_list("ItemExperiencePerLevel", "ItemExperienceType", progression)
}

/// The exported gem plus the flag needed to derive its transfigured Vaal variants.
pub(super) struct ExtractedGem {
    pub(super) gem: GemDef,
    pub(super) vaal: bool,
}

type ReadGem = for<'a> fn(&'a Dat, &ExportedGems, &GemRows<'a>) -> Result<ExtractedGem, String>;

pub(super) struct GemList {
    pub(super) effects: &'static str,
    pub(super) once: bool,
    pub(super) read: ReadGem,
}

impl ExportedGems {
    /// Read each gem effect of `SkillGems` that a `#skill` exported.
    pub(super) fn read_list(
        &self,
        dat: &Dat,
        list: &GemList,
    ) -> Result<BTreeMap<String, ExtractedGem>, String> {
        let mut gems = BTreeMap::new();
        let mut read = BTreeSet::new();
        for skill_gem in dat.rows("SkillGems")? {
            for gem_effect in skill_gem.links(list.effects, "GemEffects")? {
                let id = gem_effect.str("Id")?;
                if self.effects.contains(&id) && (!list.once || read.insert(id)) {
                    let gem = (list.read)(dat, self, &GemRows::read(skill_gem, gem_effect)?)?;
                    gems.insert(gem.gem.id.clone(), gem);
                }
            }
        }
        Ok(gems)
    }

    /// The gem effects of the released `SkillGems` that no `#skill` exports, with the names of
    /// their gems.
    pub(super) fn without_template(
        &self,
        dat: &Dat,
        list: &GemList,
    ) -> Result<BTreeMap<String, String>, String> {
        let mut gems = BTreeMap::new();
        for skill_gem in dat.rows("SkillGems")? {
            for gem_effect in skill_gem.links(list.effects, "GemEffects")? {
                let id = gem_effect.str("Id")?;
                let name = base_item(skill_gem)?.str("Name")?;
                if !self.effects.contains(&id) && !name.starts_with(NOT_RELEASED) {
                    gems.insert(id, name);
                }
            }
        }
        Ok(gems)
    }
}

/// The rows of a gem list entry: the skill gem, its base item, the gem effect, and its granted
/// effect.
pub(super) struct GemRows<'a> {
    pub(super) skill_gem: Row<'a>,
    pub(super) base: Row<'a>,
    pub(super) gem_effect: Row<'a>,
    pub(super) granted: Row<'a>,
    pub(super) id: String,
}

impl<'a> GemRows<'a> {
    pub(super) fn read(skill_gem: Row<'a>, gem_effect: Row<'a>) -> Result<Self, String> {
        let id = gem_effect.str("Id")?;
        Ok(Self {
            skill_gem,
            base: base_item(skill_gem)?,
            gem_effect,
            granted: gem_effect
                .link("GrantedEffect", "GrantedEffects")?
                .ok_or_else(|| format!("{id} has no GrantedEffect"))?,
            id,
        })
    }

    pub(super) fn extract(&self, name: String) -> Result<(ExtractedGem, Vec<String>), String> {
        let mut tags = BTreeSet::new();
        let mut names = Vec::new();
        for tag in self.gem_effect.links("Tags", "GemTags")? {
            tags.insert(tag.str("Id")?);
            let name = escape_ggg_string(&tag.str("Name")?);
            if !name.is_empty() {
                names.push(name);
            }
        }
        let secondary = self.gem_effect.str("SecondarySupportName")?;
        let gem = GemDef {
            id: format!("Metadata/Items/Gems/SkillGem{}", self.id),
            name,
            game_id: self.base.str("Id")?,
            granted_effect_id: self.granted.str("Id")?,
            secondary_granted_effect_id: None,
            additional_granted_effect_ids: Vec::new(),
            granted_effect_display_order: Vec::new(),
            is_support: tags.contains("support"),
            tags: tags.into_iter().collect(),
            gem_family: None,
            tag_string: String::new(),
            gem_type: None,
            tier: None,
            weapon_requirements: None,
            secondary_effect_name: (!secondary.is_empty()).then_some(secondary),
            req_str: requirement(self.skill_gem, "Str")?,
            req_dex: requirement(self.skill_gem, "Dex")?,
            req_int: requirement(self.skill_gem, "Int")?,
            natural_max_level: 1,
            is_lineage: false,
            listing: GemListing::Listed,
        };
        Ok((
            ExtractedGem {
                gem,
                vaal: self.skill_gem.flag("IsVaalGem")?,
            },
            names,
        ))
    }
}

pub(super) fn requirement(row: Row<'_>, column: &str) -> Result<u32, String> {
    u32::try_from(row.int(column)?).map_err(|err| format!("invalid {column}: {err}"))
}

pub(super) fn natural_max_level(dat: &Dat, row: Row<'_>) -> Result<u32, String> {
    u32::try_from(progression_levels(dat, row)?.len().max(1)).map_err(|err| err.to_string())
}
