//! The tree differences that the Compare tab marks on the tree of the active build
//! (`GetCompareNodeColor` of upstream `PassiveTreeView.lua`).

use pob_build::TreeSpecDiff;
use pob_core::Game;

/// The differences of `diff` that the Tree view marks. Added nodes are allocated by the compared
/// build only, removed nodes by the active build only. `PoE` 1 marks only the changed overrides of
/// masteries (`is_mastery`), and `PoE` 2 marks the weapon-set differences instead.
#[must_use]
pub fn compare_tree_diff(
    diff: &TreeSpecDiff,
    game: Game,
    is_mastery: impl Fn(u32) -> bool,
) -> TreeSpecDiff {
    let mut shown = diff.clone();
    match game {
        Game::Poe1 => {
            shown.changed_overrides.retain(|&id| is_mastery(id));
            shown.weapon_set_diffs.clear();
        }
        Game::Poe2 => shown.changed_overrides.clear(),
    }
    shown
}

#[cfg(test)]
mod tests {
    use pob_build::{MasteryChange, TreeSpecDiff, WeaponSetDiff};
    use pob_core::Game;

    use super::compare_tree_diff;

    fn diff() -> TreeSpecDiff {
        TreeSpecDiff {
            added_nodes: vec![1],
            removed_nodes: vec![2],
            shared_node_count: 3,
            changed_masteries: vec![MasteryChange {
                node_id: 4,
                from_effect: 1,
                to_effect: 2,
            }],
            changed_jewels: vec![5],
            changed_overrides: vec![6, 8],
            weapon_set_diffs: vec![WeaponSetDiff {
                set_number: 1,
                added_nodes: vec![7],
                removed_nodes: vec![],
            }],
            ..TreeSpecDiff::default()
        }
    }

    #[test]
    fn poe1_keeps_mastery_overrides_and_poe2_keeps_weapon_set_diffs() {
        let full = diff();
        let poe1 = compare_tree_diff(&full, Game::Poe1, |id| id == 6);
        assert_eq!(
            poe1,
            TreeSpecDiff {
                changed_overrides: vec![6],
                weapon_set_diffs: vec![],
                ..diff()
            }
        );
        let poe2 = compare_tree_diff(&full, Game::Poe2, |id| id == 6);
        assert_eq!(
            poe2,
            TreeSpecDiff {
                changed_overrides: vec![],
                ..diff()
            }
        );
    }
}
