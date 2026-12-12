//! Gems in the sockets of items: their level and quality, and the color of their socket.

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModStore, SocketInfo};
use pob_data_gen::game_data::{GameDataBundle, GemColor, SkillDef};

use super::properties::{gem_level, gem_property_sources, quality_bonus};
use super::{active_skill_set, effective_slot, gem_tags, resolve_gem};
use crate::calc::gear::{SlotItem, socket_letter};
use crate::calc::setup::Env;
use crate::calc::setup::granted_skills::GrantedSkill;

/// `data.misc.MatchingSocketQualityBonus`.
const MATCHING_SOCKET_QUALITY: u32 = 10;

/// What the socket groups of a build depend on.
#[derive(Clone, Copy)]
pub(in crate::calc) struct Socketing<'a, 's> {
    pub(in crate::calc) doc: &'a BuildDocument,
    pub(in crate::calc) data: &'a GameDataBundle,
    pub(in crate::calc) db: &'s dyn ModStore,
    pub(in crate::calc) gear: &'s [SlotItem],
    /// Skills that items and passives grant.
    pub(in crate::calc) granted: &'s [GrantedSkill],
}

/// Level and quality of a gem, and what adds to them.
pub(in crate::calc) struct GemValues {
    /// Level with the bonus of modifiers.
    pub(in crate::calc) level: u32,
    own_quality: u32,
    /// Quality that modifiers add.
    pub(in crate::calc) modifier_quality: u32,
    /// Quality that the color of the socket adds.
    pub(in crate::calc) socket_quality: u32,
}

impl GemValues {
    /// Quality with the bonuses.
    pub(in crate::calc) const fn quality(&self) -> u32 {
        self.own_quality + self.modifier_quality + self.socket_quality
    }
}

impl<'a> Env<'a> {
    /// The socket groups of the player.
    pub(in crate::calc) fn socketing(&self) -> Socketing<'a, '_> {
        Socketing {
            doc: self.doc,
            data: self.data,
            db: &self.db,
            gear: &self.gear,
            granted: &self.granted_skills,
        }
    }
}

impl Socketing<'_, '_> {
    /// Letter of the socket `index` of the item in `slot`.
    fn socket(&self, slot: &str, index: usize) -> Option<&'static str> {
        let item = self.gear.iter().find(|item| item.slot == slot)?;
        socket_letter(*item.sockets.get(index)?)
    }

    /// Level and quality of a gem with its bonuses.
    pub(in crate::calc) fn level_and_quality(
        &self,
        gem: (&SkillGroup, usize),
        skill: &SkillDef,
    ) -> (u32, u32) {
        let values = self.gem_values(gem, skill);
        (values.level, values.quality())
    }

    /// Level and quality of a gem (`applyGemMods`). A granted skill has only the quality of a
    /// matching socket.
    pub(in crate::calc) fn gem_values(
        &self,
        (group, index): (&SkillGroup, usize),
        skill: &SkillDef,
    ) -> GemValues {
        let spec = group.gems.get(index);
        let mut values = GemValues {
            level: spec.and_then(|spec| spec.level).unwrap_or(1),
            own_quality: spec.and_then(|spec| spec.quality).unwrap_or(0),
            modifier_quality: 0,
            socket_quality: 0,
        };
        let Some(spec) = spec else {
            return values;
        };
        values.socket_quality = self.color_quality(group, index);
        if group.source.is_some() {
            values.level = valid_level(skill, None, values.level);
            return values;
        }
        let cfg = self.gem_cfg(group, index);
        let tags = gem_tags(self.data, spec);
        let level = gem_level(self.db, skill, tags, &cfg, values.level);
        let natural_max = resolve_gem(self.data, spec).map(|gem| gem.natural_max_level);
        values.level = valid_level(skill, natural_max, level);
        values.modifier_quality = quality_bonus(self.db, skill, tags, &cfg);
        values
    }

    /// The configuration of the modifiers of the gem `index` of `group`, in its socket.
    fn gem_cfg(&self, group: &SkillGroup, index: usize) -> EvalConfig {
        let slot = gem_slot(group);
        let color = slot.as_deref().and_then(|slot| self.socket(slot, index));
        EvalConfig {
            socket: SocketInfo {
                color: color.map(str::to_owned),
                number: color.and_then(|_| u32::try_from(index + 1).ok()),
                ..SocketInfo::default()
            },
            slot_name: slot,
            ..EvalConfig::default()
        }
    }

    /// The item and global modifiers for a gem property.
    pub(in crate::calc) fn gem_property_sources(
        &self,
        (group, index): (&SkillGroup, usize),
        skill: &SkillDef,
        key: &str,
    ) -> (f64, f64) {
        let Some(spec) = group.gems.get(index).filter(|_| group.source.is_none()) else {
            return (0.0, 0.0);
        };
        let cfg = self.gem_cfg(group, index);
        let gem = (skill, gem_tags(self.data, spec));
        gem_property_sources(self.db, gem, &cfg, key)
    }

    /// Bonus quality of a gem in a socket of its color (`getMatchingSocketQuality`).
    fn color_quality(&self, group: &SkillGroup, index: usize) -> u32 {
        let Some(slot) = group.slot.as_deref().map(effective_slot) else {
            return 0;
        };
        let cfg = EvalConfig {
            slot_name: Some(slot.clone()),
            ..EvalConfig::default()
        };
        let color = group
            .gems
            .get(index)
            .and_then(|spec| self.granted_effect(group, spec))
            .and_then(|skill| skill.color)
            .and_then(socket_color);
        let socket = self.socket(&slot, socket_offset(self.doc, group) + index);
        let matches =
            self.db.flag(&["SocketAlwaysMatches"], &cfg) || (color.is_some() && socket == color);
        if matches { MATCHING_SOCKET_QUALITY } else { 0 }
    }

    /// Effect whose color the socket must match: the granted skill, or the first effect of the gem
    /// (`gemInstance.grantedEffect or gemInstance.gemData.grantedEffect`).
    fn granted_effect(&self, group: &SkillGroup, spec: &GemSpec) -> Option<&SkillDef> {
        if group.source.is_some() {
            return spec
                .skill_id
                .as_deref()
                .and_then(|id| self.data.skill_by_id(id));
        }
        let gem = resolve_gem(self.data, spec)?;
        self.data.skill_by_id(&gem.granted_effect_id)
    }
}

/// Slot of the gems of a group. Granted skills are not gems, so they have no slot
/// (`CalcSetup.lua:1921`).
pub(in crate::calc) fn gem_slot(group: &SkillGroup) -> Option<String> {
    let slot = group.slot.as_deref().filter(|_| group.source.is_none());
    slot.map(effective_slot)
}

/// Letter of the socket that matches a color. White matches no socket.
const fn socket_color(color: GemColor) -> Option<&'static str> {
    match color {
        GemColor::Red => Some("R"),
        GemColor::Green => Some("G"),
        GemColor::Blue => Some("B"),
        GemColor::White => None,
    }
}

/// Number of gems in earlier groups of the same slot. Disabled gems and groups count too.
fn socket_offset(doc: &BuildDocument, group: &SkillGroup) -> usize {
    active_skill_set(doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .take_while(|other| !std::ptr::eq(*other, group))
        .filter(|other| other.slot.is_some() && other.slot == group.slot)
        .map(|other| other.gems.len())
        .sum()
}

/// Counts of gems by color, for the `SocketedIn` tags of a socket group.
pub(in crate::calc) fn count_gem_colors(
    data: &GameDataBundle,
    spec: &GemSpec,
    info: &mut SocketInfo,
) {
    let has = |tag: &str| u32::from(gem_tags(data, spec).iter().any(|t| t == tag));
    info.strength_gems += has("strength");
    info.dexterity_gems += has("dexterity");
    info.intelligence_gems += has("intelligence");
}

/// The level of `skill` that upstream uses for `level` (`calcLib.validateGemLevel`): the level
/// itself if the skill has it, else the level limited to the levels from 1 without a gap, else the
/// natural maximum level of the gem, else any level of the skill.
fn valid_level(skill: &SkillDef, natural_max: Option<u32>, level: u32) -> u32 {
    let has = |level: u32| skill.levels.iter().any(|def| def.level == level);
    if has(level) {
        return level;
    }
    // `#grantedEffect.levels` counts the levels from 1 up to the first gap.
    let most = u32::try_from(skill.levels.len()).unwrap_or(u32::MAX);
    let count = (1..=most)
        .take_while(|level| has(*level))
        .last()
        .unwrap_or(0);
    let mut level = level.max(1);
    if count > 0 {
        level = level.min(count);
    }
    if let Some(max) = natural_max.filter(|_| !has(level)) {
        level = max;
    }
    if has(level) {
        level
    } else {
        skill.levels.first().map_or(level, |def| def.level)
    }
}
