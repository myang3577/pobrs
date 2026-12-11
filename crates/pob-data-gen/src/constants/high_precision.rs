//! Upstream `data.highPrecisionMods`.

use pob_core::mod_db::{ModType, StoreState};
use serde::Deserialize;

/// Wire format of [`HighPrecisionMod`].
#[derive(Deserialize)]
struct RawHighPrecisionMod {
    name: String,
    mod_type: String,
    precision: i32,
}

/// Entry of upstream `data.highPrecisionMods`: a modifier that keeps extra decimal places.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawHighPrecisionMod")]
pub struct HighPrecisionMod {
    /// Modifier name, such as `CritChance`.
    pub name: String,
    /// Modifier type.
    pub mod_type: ModType,
    /// Number of decimal places kept.
    pub precision: i32,
}

impl TryFrom<RawHighPrecisionMod> for HighPrecisionMod {
    type Error = String;

    fn try_from(raw: RawHighPrecisionMod) -> Result<Self, Self::Error> {
        let mod_type = ModType::from_pob_name(&raw.mod_type)
            .ok_or_else(|| format!("unknown mod type {} on {}", raw.mod_type, raw.name))?;
        Ok(Self {
            name: raw.name,
            mod_type,
            precision: raw.precision,
        })
    }
}

/// Registers every entry of `mods` in `state`.
pub fn register_high_precision_mods(mods: &[HighPrecisionMod], state: &mut StoreState<'_>) {
    for entry in mods {
        state.set_high_precision_mod(&entry.name, entry.mod_type, entry.precision);
    }
}
