//! The items and the configuration of a build.

use pob_session::views::config_views::{ConfigKind, ConfigView};
use schemars::JsonSchema;
use serde::Serialize;

use super::{NamedSet, SessionRead, ToolResult, Tools};

/// The items of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct BuildItems {
    /// ID of the active item set.
    pub(crate) active_item_set: u32,
    /// Item sets.
    pub(crate) item_sets: Vec<NamedSet>,
    /// Equipped items of the active item set.
    pub(crate) equipped: Vec<EquippedItem>,
    /// All items of the build, equipped or not, in build order.
    pub(crate) items: Vec<BuildItem>,
}

/// An equipped item.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct EquippedItem {
    /// Slot, for example `Body Armour` or `Ring 1`.
    pub(crate) slot: String,
    /// ID of the item.
    pub(crate) item_id: u32,
}

/// An item of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct BuildItem {
    /// ID of the item in the build.
    pub(crate) id: u32,
    /// Name of the item.
    pub(crate) name: String,
    /// Item class of the base, for example `Ring`.
    pub(crate) item_type: Option<String>,
    /// Slot of the item in the active item set. `null` when the item is not equipped there.
    pub(crate) slot: Option<String>,
    /// Item text in the format of Path of Building.
    pub(crate) text: String,
}

/// The configuration of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct BuildConfig {
    /// ID of the active config set.
    pub(crate) active_config_set: u32,
    /// Config sets.
    pub(crate) config_sets: Vec<NamedSet>,
    /// Set options of the active config set.
    pub(crate) options: Vec<ConfigOption>,
    /// Numbers that empty options stand for, such as the enemy level.
    pub(crate) defaults: Vec<ConfigOption>,
    /// Custom modifier blocks of the active config set.
    pub(crate) custom_modifiers: Vec<CustomModifiers>,
}

/// An option of a config set.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ConfigOption {
    /// Name of the option, for example `enemyIsBoss`.
    pub(crate) name: String,
    /// Kind of the value: `bool`, `number`, or `text`.
    pub(crate) kind: OptionKind,
    /// Value as text.
    pub(crate) value: String,
}

/// Kind of the value of a config option.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OptionKind {
    /// `true` or `false`.
    Bool,
    /// A number.
    Number,
    /// Text.
    Text,
}

impl From<ConfigView> for ConfigOption {
    fn from(view: ConfigView) -> Self {
        Self {
            name: view.name,
            kind: match view.kind {
                ConfigKind::Bool => OptionKind::Bool,
                ConfigKind::Number => OptionKind::Number,
                ConfigKind::Text => OptionKind::Text,
            },
            value: view.value,
        }
    }
}

/// A block of custom modifiers.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct CustomModifiers {
    /// Title of the block.
    pub(crate) title: String,
    /// Whether calculations include the block.
    pub(crate) enabled: bool,
    /// Modifier lines, separated by newlines.
    pub(crate) text: String,
}

impl Tools {
    /// The items of the build of the session `id`.
    pub(crate) fn get_items(&self, id: &str) -> ToolResult<SessionRead<BuildItems>> {
        self.read_view(id, |_, view| {
            Ok(BuildItems {
                active_item_set: view.sets.active_item_set,
                item_sets: view
                    .sets
                    .item_sets
                    .into_iter()
                    .map(|set| NamedSet {
                        id: set.id,
                        title: set.title,
                    })
                    .collect(),
                equipped: view
                    .items
                    .into_iter()
                    .map(|item| EquippedItem {
                        slot: item.slot,
                        item_id: item.id,
                    })
                    .collect(),
                items: view
                    .all_items
                    .into_iter()
                    .map(|item| BuildItem {
                        id: item.id,
                        name: item.name,
                        item_type: item.item_type,
                        slot: item.equipped_slot,
                        text: item.raw,
                    })
                    .collect(),
            })
        })
    }

    /// The configuration of the build of the session `id`.
    pub(crate) fn get_config(&self, id: &str) -> ToolResult<SessionRead<BuildConfig>> {
        self.read_view(id, |_, view| {
            Ok(BuildConfig {
                active_config_set: view.sets.active_config_set,
                config_sets: view
                    .sets
                    .config_sets
                    .into_iter()
                    .map(|set| NamedSet {
                        id: set.id,
                        title: set.title,
                    })
                    .collect(),
                options: view.config.into_iter().map(ConfigOption::from).collect(),
                defaults: view
                    .config_placeholders
                    .into_iter()
                    .map(ConfigOption::from)
                    .collect(),
                custom_modifiers: view
                    .custom_mod_blocks
                    .into_iter()
                    .map(|block| CustomModifiers {
                        title: block.title,
                        enabled: block.enabled,
                        text: block.text,
                    })
                    .collect(),
            })
        })
    }
}
