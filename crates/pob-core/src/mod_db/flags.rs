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
        /// Warstaff weapon type (`PoE 2`).
        WARSTAFF = 0x2000_0000;
        /// Talisman weapon type (`PoE 2`).
        TALISMAN = 0x4000_0000;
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
