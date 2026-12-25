//! The skills that items grant.

mod default_curses;
mod equipment_grants;
mod names;
mod skills;

pub(in crate::calc) use self::default_curses::{
    apply_default_curse_stats, group_source_item_id, is_default_item_curse,
};
pub(super) use self::names::skill_named;
pub(in crate::calc) use self::skills::resolve_byrnabas_storm_caster;
pub(super) use self::skills::{ItemSkill, SlotItems, source_key};
