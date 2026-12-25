//! The `PoE 2` Atlas Masters (`AtlasClassPassiveClasses`) and their keystones
//! (`AtlasClassPassives`). A loadout picks any keystones of each Master, up to its
//! point budget.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The number of keystone rows of a Master.
pub const MASTER_KEYSTONE_ROWS: u32 = 4;

/// An Atlas Master, such as Doryani.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasMaster {
    /// Table ID, which a loadout saves, for example `Doryani`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// School of the Master, for example `Doryani's Science`.
    pub description: String,
    /// The most keystones that a loadout can take from the Master.
    pub points: u32,
    /// Keystones of the Master, by row, then in table order.
    pub keystones: Vec<AtlasMasterKeystone>,
}

/// A keystone of an Atlas Master.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtlasMasterKeystone {
    /// Table ID, which a loadout saves, for example `DoryaniKeystone1`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Row of the keystone, from 1 to [`MASTER_KEYSTONE_ROWS`]. Each Master level unlocks a row.
    pub row: u32,
    /// Stat lines.
    pub stats: Vec<String>,
    /// Flavor text.
    #[serde(rename = "flavour_text")]
    pub flavor_text: String,
    /// Icon path of the keystone, a sprite name in the `masterKeystones` category of the Atlas
    /// art.
    pub icon: String,
    /// Icon path of the chosen keystone, in the same category.
    pub icon_active: String,
}

impl AtlasMaster {
    /// The keystone with the table ID `id`.
    #[must_use]
    pub fn keystone(&self, id: &str) -> Option<&AtlasMasterKeystone> {
        self.keystones.iter().find(|keystone| keystone.id == id)
    }
}

pub(super) fn validate_masters(masters: &[AtlasMaster]) -> Result<(), String> {
    let mut master_ids = BTreeSet::new();
    let mut keystone_ids = BTreeSet::new();
    for master in masters {
        if !master_ids.insert(master.id.as_str()) {
            return Err(format!("duplicate atlas master {}", master.id));
        }
        if master.points == 0 || master.keystones.is_empty() {
            return Err(format!(
                "atlas master {} has no points or no keystones",
                master.id
            ));
        }
        for keystone in &master.keystones {
            if !keystone_ids.insert(keystone.id.as_str()) {
                return Err(format!("duplicate atlas master keystone {}", keystone.id));
            }
            if !(1..=MASTER_KEYSTONE_ROWS).contains(&keystone.row) {
                return Err(format!(
                    "atlas master keystone {} is on row {}, not 1 to {MASTER_KEYSTONE_ROWS}",
                    keystone.id, keystone.row
                ));
            }
        }
    }
    Ok(())
}
