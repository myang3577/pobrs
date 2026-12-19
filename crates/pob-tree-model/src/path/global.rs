//! The `PoE` 2 rules of the global nodes in a weapon set (`PassiveTreeView.lua`
//! `shouldBlockGlobalNodeAllocation`, `shouldBlockGlobalNodeDeallocation`, and
//! `AddGlobalNodeWarningsToTooltip`).

use super::finder::PathFinder;
use crate::layout::{GraphNode, NodeStyle};
use crate::overlay::WeaponSet;

/// Why a click on a global node does nothing, and how to allow it, as upstream says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalNodeBlock {
    /// The warning.
    pub warning: String,
    /// How to allow the click.
    pub tip: String,
}

/// The number of the weapon set, as upstream shows it.
fn set_number(set: WeaponSet) -> u8 {
    match set {
        WeaponSet::First => 1,
        WeaponSet::Second => 2,
        WeaponSet::Third => 3,
    }
}

/// The plural name of a global node kind. Keystones and jewel sockets are global: their effect
/// does not depend on the weapon set.
fn global_kind_text(node: &GraphNode) -> Option<&'static str> {
    match node.kind {
        NodeStyle::Keystone => Some("keystones"),
        NodeStyle::Socket => Some("jewel sockets"),
        NodeStyle::Normal | NodeStyle::Notable | NodeStyle::Mastery | NodeStyle::Start => None,
    }
}

impl PathFinder<'_> {
    /// Whether a node of `path` before the node, or a node next to it, is allocated in a weapon
    /// set.
    fn is_connected_to_weapon_set(&self, id: u32, path: &[u32]) -> bool {
        let in_set = |next: &u32| {
            self.allocated().contains(next) && self.weapon_sets().set_of(*next).is_some()
        };
        path.iter().filter(|&&step| step != id).any(in_set)
            || self.neighbors(id).any(|next| in_set(&next))
    }

    /// Why a click on node `id` in allocation mode `mode` does nothing: a global node is
    /// allocated and removed only from the main tree, and not through the nodes of a weapon set.
    /// `None` when the click can change the node.
    #[must_use]
    pub fn global_block(&self, id: u32, mode: Option<WeaponSet>) -> Option<GlobalNodeBlock> {
        let text = global_kind_text(self.graph().node(id)?)?;
        if self.allocated().contains(&id) {
            let set = mode?;
            if self.weapon_sets().set_of(id).is_some() {
                return None;
            }
            return Some(GlobalNodeBlock {
                warning: format!(
                    "Cannot deallocate global {text} from weapon set {}",
                    set_number(set)
                ),
                tip: format!("Tip: Switch to main tree (Alt+scroll) to deallocate {text}"),
            });
        }
        let path = self.path_in(id, mode)?;
        if let Some(set) = mode {
            return Some(GlobalNodeBlock {
                warning: format!(
                    "Cannot allocate {text} while weapon set {} is selected",
                    set_number(set)
                ),
                tip: format!("Tip: Switch to main tree (Alt+scroll) to allocate {text}"),
            });
        }
        self.is_connected_to_weapon_set(id, &path)
            .then(|| GlobalNodeBlock {
                warning: format!("Cannot allocate {text} - connected to weapon set nodes"),
                tip: "Tip: Deallocate weapon set nodes in the connection path to allow allocation"
                    .to_owned(),
            })
    }
}
