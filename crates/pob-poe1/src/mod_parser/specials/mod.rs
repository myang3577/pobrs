//! Whole-line specials that real `PoE 1` builds use.

mod accuracy;
mod ailments;
mod attributes;
mod auras;
mod block_luck;
mod critical_strikes;
mod culling;
mod flasks_shrines;
mod kill_recovery;
mod leech;
mod projectiles;
mod supports;
mod tag_phrases;
mod utility;

pub(super) use accuracy::ACCURACY_SPECIALS;
pub(super) use ailments::AILMENT_SPECIALS;
pub(super) use attributes::ATTRIBUTE_SPECIALS;
pub(super) use auras::AURA_SPECIALS;
pub(super) use block_luck::BLOCK_LUCK_SPECIALS;
pub(super) use critical_strikes::CRITICAL_STRIKE_SPECIALS;
pub(super) use culling::CULLING_SPECIALS;
pub(super) use flasks_shrines::{
    FLASK_CHARGE_SPECIALS, FLASK_IMMUNITY_SPECIALS, FLASK_RESIST_SPECIALS, SHRINE_SPECIALS,
};
pub(super) use kill_recovery::KILL_RECOVERY_SPECIALS;
pub(super) use leech::LEECH_SPECIALS;
pub(super) use projectiles::PROJECTILE_SPECIALS;
pub(super) use supports::{SUPPORT_SPECIALS, lookup_trigger};
pub(super) use tag_phrases::{CONDITION_TAGS, MULTIPLIER_TAGS};
pub(super) use utility::UTILITY_SPECIALS;

/// The words of `name`, each with an upper-case first letter.
pub(in crate::mod_parser) fn capitalized_words(name: &str) -> impl Iterator<Item = String> + '_ {
    name.split_whitespace().map(|word| {
        let mut chars = word.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect::<String>()
        })
    })
}

/// Every whole-line special table, in lookup order.
pub(super) const SPECIAL_TABLES: [&[(&str, super::special::Build)]; 16] = [
    UTILITY_SPECIALS,
    ACCURACY_SPECIALS,
    AILMENT_SPECIALS,
    ATTRIBUTE_SPECIALS,
    CRITICAL_STRIKE_SPECIALS,
    PROJECTILE_SPECIALS,
    LEECH_SPECIALS,
    SHRINE_SPECIALS,
    FLASK_CHARGE_SPECIALS,
    FLASK_IMMUNITY_SPECIALS,
    FLASK_RESIST_SPECIALS,
    SUPPORT_SPECIALS,
    CULLING_SPECIALS,
    AURA_SPECIALS,
    KILL_RECOVERY_SPECIALS,
    BLOCK_LUCK_SPECIALS,
];
