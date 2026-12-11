//! Attributes, life, mana, costs, and reservations.

use crate::mod_parser::part::part;
use crate::mod_parser::skill_type::{ATTACK, AURA, RETALIATION, SPELL};
use crate::mod_parser::tag::skill_type;

use super::{NameEntry, name, name_with};

pub(super) static RESOURCES_NAMES: &[NameEntry] = &[
    // Attributes
    name("strength", &["Str"]),
    name("dexterity", &["Dex"]),
    name("intelligence", &["Int"]),
    name("omniscience", &["Omni"]),
    name("strength and dexterity", &["Str", "Dex", "StrDex"]),
    name("strength and intelligence", &["Str", "Int", "StrInt"]),
    name("dexterity and intelligence", &["Dex", "Int", "DexInt"]),
    name("attributes", &["Str", "Dex", "Int", "All"]),
    name("all attributes", &["Str", "Dex", "Int", "All"]),
    name("devotion", &["Devotion"]),
    // Life/mana
    name("life", &["Life"]),
    name("maximum life", &["Life"]),
    name("life regeneration rate", &["LifeRegen"]),
    name(
        "life regeneration also applies to energy shield",
        &["LifeRegenAppliesToEnergyShield"],
    ),
    name("life and mana", &["Life", "Mana"]),
    name("maximum life and mana", &["Life", "Mana"]),
    name("mana", &["Mana"]),
    name("maximum mana", &["Mana"]),
    name("mana regeneration", &["ManaRegen"]),
    name("mana regeneration rate", &["ManaRegen"]),
    name("mana cost", &["ManaCost"]),
    name("mana cost of", &["ManaCost"]),
    name("mana cost of skills", &["ManaCost"]),
    name_with("mana cost of attacks", &["ManaCost"], || {
        part().tag(skill_type(ATTACK))
    }),
    name("total cost", &["Cost"]),
    name("total mana cost", &["ManaCost"]),
    name("total mana cost of skills", &["ManaCost"]),
    name("life cost of skills", &["LifeCost"]),
    name("rage cost of skills", &["RageCost"]),
    name("souls per use", &["SoulCost"]),
    name("cost of", &["Cost"]),
    name("cost of skills", &["Cost"]),
    name_with("cost of attacks", &["Cost"], || {
        part().tag(skill_type(ATTACK))
    }),
    name_with("cost of retaliation skills", &["Cost"], || {
        part().tag(skill_type(RETALIATION))
    }),
    // Cost efficiency
    name("cost efficiency", &["CostEfficiency"]),
    name("cost efficiency of skills", &["CostEfficiency"]),
    name_with("cost efficiency of attacks", &["CostEfficiency"], || {
        part().tag(skill_type(ATTACK))
    }),
    name_with("cost efficiency of spells", &["CostEfficiency"], || {
        part().tag(skill_type(SPELL))
    }),
    name("mana cost efficiency", &["ManaCostEfficiency"]),
    name("mana cost efficiency of skills", &["ManaCostEfficiency"]),
    name_with(
        "mana cost efficiency of attacks",
        &["ManaCostEfficiency"],
        || part().tag(skill_type(ATTACK)),
    ),
    name_with(
        "mana cost efficiency of spells",
        &["ManaCostEfficiency"],
        || part().tag(skill_type(SPELL)),
    ),
    name("life cost efficiency", &["LifeCostEfficiency"]),
    name("life cost efficiency of skills", &["LifeCostEfficiency"]),
    name_with(
        "life cost efficiency of attacks",
        &["LifeCostEfficiency"],
        || part().tag(skill_type(ATTACK)),
    ),
    name_with(
        "life cost efficiency of spells",
        &["LifeCostEfficiency"],
        || part().tag(skill_type(SPELL)),
    ),
    name("energy shield cost efficiency", &["ESCostEfficiency"]),
    name(
        "energy shield cost efficiency of skills",
        &["ESCostEfficiency"],
    ),
    name("es cost efficiency", &["ESCostEfficiency"]),
    name("es cost efficiency of skills", &["ESCostEfficiency"]),
    name("soul cost efficiency", &["SoulCostEfficiency"]),
    name("soul cost efficiency of skills", &["SoulCostEfficiency"]),
    name("rage cost efficiency", &["RageCostEfficiency"]),
    name("rage cost efficiency of skills", &["RageCostEfficiency"]),
    name("mana reserved", &["ManaReserved"]),
    name("mana reservation", &["ManaReserved"]),
    name_with("mana reservation of skills", &["ManaReserved"], || {
        part().tag(skill_type(AURA))
    }),
    name(
        "mana reservation efficiency of skills",
        &["ManaReservationEfficiency"],
    ),
    name("life reserved", &["LifeReserved"]),
    name("life reservation", &["LifeReserved"]),
    name_with("life reservation of skills", &["LifeReserved"], || {
        part().tag(skill_type(AURA))
    }),
    name(
        "life reservation efficiency of skills",
        &["LifeReservationEfficiency"],
    ),
    name("reservation of skills", &["Reserved"]),
    name_with(
        "mana reservation if cast as an aura",
        &["ManaReserved"],
        || part().tag(skill_type(AURA)),
    ),
    name_with("reservation if cast as an aura", &["Reserved"], || {
        part().tag(skill_type(AURA))
    }),
    name("reservation", &["Reserved"]),
    name("reservation efficiency", &["ReservationEfficiency"]),
    name(
        "reservation efficiency of skills",
        &["ReservationEfficiency"],
    ),
    name(
        "mana reservation efficiency",
        &["ManaReservationEfficiency"],
    ),
    name(
        "life reservation efficiency",
        &["LifeReservationEfficiency"],
    ),
];
