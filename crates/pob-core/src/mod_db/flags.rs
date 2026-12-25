//! Bitmask newtypes for `PoB` `ModFlag` and `KeywordFlag` values.
//!
//! Both types hold 64 bits so `PoE 1` (32-bit) and `PoE 2` (64-bit) flag sets share one
//! representation. Game crates map their own bit assignments with `from_bits`.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use serde::{Deserialize, Serialize};

/// Defines a `u64` bitmask newtype with set operations and operators.
macro_rules! bit_flags {
    ($(#[$meta:meta])* $name:ident { $($(#[$cmeta:meta])* $cname:ident = $bits:expr;)* }) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(u64);

        impl $name {
            /// No bits set.
            pub const NONE: Self = Self(0);
            $($(#[$cmeta])* pub const $cname: Self = Self($bits);)*

            /// Creates a value from raw bits.
            #[must_use]
            pub const fn from_bits(bits: u64) -> Self {
                Self(bits)
            }

            /// Returns the raw bits.
            #[must_use]
            pub const fn bits(self) -> u64 {
                self.0
            }

            /// Returns `true` when no bit is set.
            #[must_use]
            pub const fn is_empty(self) -> bool {
                self.0 == 0
            }

            /// Returns `true` when every bit of `other` is set in `self`.
            #[must_use]
            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }

            /// Returns `true` when `self` and `other` share at least one bit.
            #[must_use]
            pub const fn intersects(self, other: Self) -> bool {
                self.0 & other.0 != 0
            }

            /// Returns the union of both sets.
            #[must_use]
            pub const fn union(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }

            /// Returns the intersection of both sets.
            #[must_use]
            pub const fn intersection(self, other: Self) -> Self {
                Self(self.0 & other.0)
            }
        }

        impl BitOr for $name {
            type Output = Self;
            fn bitor(self, rhs: Self) -> Self {
                self.union(rhs)
            }
        }

        impl BitOrAssign for $name {
            fn bitor_assign(&mut self, rhs: Self) {
                self.0 |= rhs.0;
            }
        }

        impl BitAnd for $name {
            type Output = Self;
            fn bitand(self, rhs: Self) -> Self {
                self.intersection(rhs)
            }
        }

        impl BitAndAssign for $name {
            fn bitand_assign(&mut self, rhs: Self) {
                self.0 &= rhs.0;
            }
        }
    };
}

bit_flags! {
    /// Damage-mode, source, and weapon bits that a modifier requires (`PoB` `ModFlag`).
    ///
    /// Constants without a prefix hold the bit values shared by `PoE 1` and `PoE 2`. The weapon
    /// types from `CROSSBOW` to `TALISMAN` exist in `PoE 2` only. Their bits are the `PoE 1`
    /// weapon class bits, so do not mix the two games. The `PoE 1` weapon class bits
    /// (`WeaponMelee`, `WeaponRanged`, `Weapon1H`, `Weapon2H`) are not constants here. Game
    /// crates build them with [`ModFlags::from_bits`].
    ModFlags {
        /// Attack damage mode.
        ATTACK = 0x1;
        /// Spell damage mode.
        SPELL = 0x2;
        /// Hit damage mode.
        HIT = 0x4;
        /// Damage over time mode.
        DOT = 0x8;
        /// Cast mode.
        CAST = 0x10;
        /// Thorns damage mode (`PoE 2`).
        THORNS = 0x20;
        /// Melee source.
        MELEE = 0x100;
        /// Area source.
        AREA = 0x200;
        /// Projectile source.
        PROJECTILE = 0x400;
        /// Mask of the area and projectile source bits.
        SOURCE_MASK = 0x600;
        /// Ailment damage.
        AILMENT = 0x800;
        /// Melee hit.
        MELEE_HIT = 0x1000;
        /// Weapon damage.
        WEAPON = 0x2000;
        /// Axe weapon type.
        AXE = 0x1_0000;
        /// Bow weapon type.
        BOW = 0x2_0000;
        /// Claw weapon type.
        CLAW = 0x4_0000;
        /// Dagger weapon type.
        DAGGER = 0x8_0000;
        /// Mace weapon type.
        MACE = 0x10_0000;
        /// Staff weapon type.
        STAFF = 0x20_0000;
        /// Sword weapon type.
        SWORD = 0x40_0000;
        /// Wand weapon type.
        WAND = 0x80_0000;
        /// Unarmed.
        UNARMED = 0x100_0000;
        /// Fishing rod weapon type.
        FISHING = 0x200_0000;
        /// Crossbow weapon type (`PoE 2`).
        CROSSBOW = 0x400_0000;
        /// Flail weapon type (`PoE 2`).
        FLAIL = 0x800_0000;
        /// Spear weapon type (`PoE 2`).
        SPEAR = 0x1000_0000;
        /// Quarterstaff weapon type (`PoE 2`).
        QUARTERSTAFF = 0x2000_0000;
        /// Talisman weapon type (`PoE 2`).
        TALISMAN = 0x4000_0000;
        /// Trap weapon type (`PoE 2`).
        TRAP = 0x8000_0000;
        /// Melee weapon class (`PoE 2` `WeaponMelee`).
        POE2_WEAPON_MELEE = 0x1_0000_0000;
        /// Ranged weapon class (`PoE 2` `WeaponRanged`).
        POE2_WEAPON_RANGED = 0x2_0000_0000;
        /// One-handed weapon class (`PoE 2` `Weapon1H`).
        POE2_WEAPON_1H = 0x4_0000_0000;
        /// Two-handed weapon class (`PoE 2` `Weapon2H`).
        POE2_WEAPON_2H = 0x8_0000_0000;
        /// `PoE 1` `WeaponMask` (weapon types plus the `Weapon2H` class bit).
        POE1_WEAPON_MASK = 0x2FFF_0000;
        /// `PoE 2` `WeaponMask` (weapon types plus the weapon class bits).
        POE2_WEAPON_MASK = 0xF_5FFF_0000;
    }
}

bit_flags! {
    /// Skill keyword bits that a modifier requires (`PoB` `KeywordFlag`).
    ///
    /// `PoE 1` and `PoE 2` use the same assignments. A modifier matches when it shares any
    /// keyword with the query, or all of them when it carries [`KeywordFlags::MATCH_ALL`].
    KeywordFlags {
        /// Aura keyword.
        AURA = 0x1;
        /// Curse keyword.
        CURSE = 0x2;
        /// Warcry keyword.
        WARCRY = 0x4;
        /// Movement keyword.
        MOVEMENT = 0x8;
        /// Physical keyword.
        PHYSICAL = 0x10;
        /// Fire keyword.
        FIRE = 0x20;
        /// Cold keyword.
        COLD = 0x40;
        /// Lightning keyword.
        LIGHTNING = 0x80;
        /// Chaos keyword.
        CHAOS = 0x100;
        /// Vaal keyword.
        VAAL = 0x200;
        /// Bow keyword.
        BOW = 0x400;
        /// Arrow keyword.
        ARROW = 0x800;
        /// Trap keyword.
        TRAP = 0x1000;
        /// Mine keyword.
        MINE = 0x2000;
        /// Totem keyword.
        TOTEM = 0x4000;
        /// Minion keyword.
        MINION = 0x8000;
        /// Attack keyword.
        ATTACK = 0x1_0000;
        /// Spell keyword.
        SPELL = 0x2_0000;
        /// Hit keyword.
        HIT = 0x4_0000;
        /// Ailment keyword.
        AILMENT = 0x8_0000;
        /// Brand keyword.
        BRAND = 0x10_0000;
        /// Poison keyword.
        POISON = 0x20_0000;
        /// Bleed keyword.
        BLEED = 0x40_0000;
        /// Ignite keyword.
        IGNITE = 0x80_0000;
        /// Physical damage over time keyword.
        PHYSICAL_DOT = 0x100_0000;
        /// Lightning damage over time keyword.
        LIGHTNING_DOT = 0x200_0000;
        /// Cold damage over time keyword.
        COLD_DOT = 0x400_0000;
        /// Fire damage over time keyword.
        FIRE_DOT = 0x800_0000;
        /// Chaos damage over time keyword.
        CHAOS_DOT = 0x1000_0000;
        /// Require all keywords of the modifier instead of any.
        MATCH_ALL = 0x4000_0000;
    }
}

impl KeywordFlags {
    /// Returns `true` when a query with `self` keywords satisfies `mod_flags` (`PoB`
    /// `MatchKeywordFlags`).
    #[must_use]
    pub const fn matches(self, mod_flags: Self) -> bool {
        let match_all = mod_flags.0 & Self::MATCH_ALL.0 != 0;
        let wanted = mod_flags.0 & !Self::MATCH_ALL.0;
        let have = self.0 & !Self::MATCH_ALL.0;
        if match_all {
            have & wanted == wanted
        } else {
            wanted == 0 || have & wanted != 0
        }
    }
}

/// Upstream `ModFlag` names that both games have, with their bits.
const SHARED_MOD_FLAG_NAMES: [(&str, u64); 22] = [
    ("Attack", 0x1),
    ("Spell", 0x2),
    ("Hit", 0x4),
    ("Dot", 0x8),
    ("Cast", 0x10),
    ("Melee", 0x100),
    ("Area", 0x200),
    ("Projectile", 0x400),
    ("SourceMask", 0x600),
    ("Ailment", 0x800),
    ("MeleeHit", 0x1000),
    ("Weapon", 0x2000),
    ("Axe", 0x1_0000),
    ("Bow", 0x2_0000),
    ("Claw", 0x4_0000),
    ("Dagger", 0x8_0000),
    ("Mace", 0x10_0000),
    ("Staff", 0x20_0000),
    ("Sword", 0x40_0000),
    ("Wand", 0x80_0000),
    ("Unarmed", 0x100_0000),
    ("Fishing", 0x200_0000),
];

/// Upstream `ModFlag` names of `PoE 1` only.
const POE1_MOD_FLAG_NAMES: [(&str, u64); 5] = [
    ("WeaponMelee", 0x400_0000),
    ("WeaponRanged", 0x800_0000),
    ("Weapon1H", 0x1000_0000),
    ("Weapon2H", 0x2000_0000),
    ("WeaponMask", 0x2FFF_0000),
];

/// Upstream `ModFlag` names of `PoE 2` only.
const POE2_MOD_FLAG_NAMES: [(&str, u64); 12] = [
    ("Thorns", 0x20),
    ("Crossbow", 0x400_0000),
    ("Flail", 0x800_0000),
    ("Spear", 0x1000_0000),
    ("Quarterstaff", 0x2000_0000),
    ("Talisman", 0x4000_0000),
    ("Trap", 0x8000_0000),
    ("WeaponMelee", 0x1_0000_0000),
    ("WeaponRanged", 0x2_0000_0000),
    ("Weapon1H", 0x4_0000_0000),
    ("Weapon2H", 0x8_0000_0000),
    ("WeaponMask", 0xF_5FFF_0000),
];

/// Upstream `KeywordFlag` names, with their bits. Both games have the same.
const KEYWORD_FLAG_NAMES: [(&str, u64); 30] = [
    ("Aura", 0x1),
    ("Curse", 0x2),
    ("Warcry", 0x4),
    ("Movement", 0x8),
    ("Physical", 0x10),
    ("Fire", 0x20),
    ("Cold", 0x40),
    ("Lightning", 0x80),
    ("Chaos", 0x100),
    ("Vaal", 0x200),
    ("Bow", 0x400),
    ("Arrow", 0x800),
    ("Trap", 0x1000),
    ("Mine", 0x2000),
    ("Totem", 0x4000),
    ("Minion", 0x8000),
    ("Attack", 0x1_0000),
    ("Spell", 0x2_0000),
    ("Hit", 0x4_0000),
    ("Ailment", 0x8_0000),
    ("Brand", 0x10_0000),
    ("Poison", 0x20_0000),
    ("Bleed", 0x40_0000),
    ("Ignite", 0x80_0000),
    ("PhysicalDot", 0x100_0000),
    ("LightningDot", 0x200_0000),
    ("ColdDot", 0x400_0000),
    ("FireDot", 0x800_0000),
    ("ChaosDot", 0x1000_0000),
    ("MatchAll", 0x4000_0000),
];

fn find_bits(table: &[(&str, u64)], name: &str) -> Option<u64> {
    table
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, bits)| *bits)
}

impl ModFlags {
    /// The flag of an upstream `ModFlag` name of `game`, such as `Attack`.
    #[must_use]
    pub fn from_upstream_name(game: crate::Game, name: &str) -> Option<Self> {
        let own: &[(&str, u64)] = match game {
            crate::Game::Poe1 => &POE1_MOD_FLAG_NAMES,
            crate::Game::Poe2 => &POE2_MOD_FLAG_NAMES,
        };
        find_bits(&SHARED_MOD_FLAG_NAMES, name)
            .or_else(|| find_bits(own, name))
            .map(Self)
    }
}

impl KeywordFlags {
    /// The flag of an upstream `KeywordFlag` name, such as `Spell`.
    #[must_use]
    pub fn from_upstream_name(name: &str) -> Option<Self> {
        find_bits(&KEYWORD_FLAG_NAMES, name).map(Self)
    }
}

/// `modLib.formatFlags`: the names whose bits are all in `bits`, in order and separated by
/// commas. `None` when no name matches.
fn flag_names(tables: &[&[(&str, u64)]], bits: u64) -> Option<String> {
    let mut names: Vec<&str> = tables
        .iter()
        .flat_map(|table| table.iter())
        .filter(|(_, value)| bits & value == *value)
        .map(|(name, _)| *name)
        .collect();
    names.sort_unstable();
    (!names.is_empty()).then(|| names.join(","))
}

/// The upstream `ModFlag` names of `bits` in `game`, as `modLib.formatFlags` writes them.
#[must_use]
pub fn mod_flag_names(game: crate::Game, bits: u64) -> Option<String> {
    let own: &[(&str, u64)] = match game {
        crate::Game::Poe1 => &POE1_MOD_FLAG_NAMES,
        crate::Game::Poe2 => &POE2_MOD_FLAG_NAMES,
    };
    flag_names(&[&SHARED_MOD_FLAG_NAMES, own], bits)
}

/// The upstream `KeywordFlag` names of `bits`, as `modLib.formatFlags` writes them.
#[must_use]
pub fn keyword_flag_names(bits: u64) -> Option<String> {
    flag_names(&[&KEYWORD_FLAG_NAMES], bits)
}
