//! `PoE 1` weapon class flags, which `pob_core` leaves to the game crate.

use pob_core::mod_db::ModFlags;

/// Melee weapon class.
pub(crate) const WEAPON_MELEE: ModFlags = ModFlags::from_bits(0x0400_0000);
/// Ranged weapon class.
pub(crate) const WEAPON_RANGED: ModFlags = ModFlags::from_bits(0x0800_0000);
/// One-handed weapon class.
pub(crate) const WEAPON_1H: ModFlags = ModFlags::from_bits(0x1000_0000);
/// Two-handed weapon class.
pub(crate) const WEAPON_2H: ModFlags = ModFlags::from_bits(0x2000_0000);
