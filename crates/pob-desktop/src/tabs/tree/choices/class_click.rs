//! Clicking a class start, ascendancy, or `PoE` 1 bloodline node on the passive tree.

use pob_build::ClassPick;
use pob_session::BuildView;
use pob_session::views::tree::nodes::{NodeChoice, TreeNodeView};

use crate::header::PendingClassChange;
use crate::tabs::tree::model::{TreeAscendancyInfo, TreeAscendancyKind};

/// Action triggered by clicking an unallocated class, ascendancy, or bloodline node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClassClickAction {
    /// Switch character class and/or ascendancy (may require confirmation modal).
    ClassChange(PendingClassChange),
    /// Switch `PoE` 1 secondary ascendancy (bloodline) and allocate `node_id`.
    Bloodline { id: u32, node_id: u32 },
}

/// Returns whether `node` is a `PoE` 2 variant preview node (`effect_id: None`), which cannot be
/// allocated directly.
#[must_use]
pub(crate) fn is_variant_preview(node: &TreeNodeView) -> bool {
    node.variant_requirement
        .is_some_and(|req| req.effect_id.is_none())
}

/// Checks whether clicking unallocated `node` should switch the build's class, ascendancy, or
/// bloodline.
#[must_use]
pub(crate) fn select_class_of(
    node: &TreeNodeView,
    ascendancies: &[TreeAscendancyInfo],
    build: &BuildView,
) -> Option<ClassClickAction> {
    if let Some(NodeChoice::Class {
        class_id,
        class_name,
    }) = &node.choice
    {
        if build.class.is_some_and(|class| class.class_id == *class_id) {
            return None;
        }
        return Some(ClassClickAction::ClassChange(PendingClassChange {
            class: ClassPick {
                class_id: *class_id,
                ascend_class_id: 0,
            },
            class_name: class_name.clone(),
            node_id: None,
        }));
    }

    let asc_name = node.ascendancy_name.as_deref()?;
    let clicked = ascendancies
        .iter()
        .find(|entry| entry.node_name == asc_name)?;
    match &clicked.kind {
        TreeAscendancyKind::Bloodline { id } => {
            if build.secondary_ascendancy == *id {
                return None;
            }
            Some(ClassClickAction::Bloodline {
                id: *id,
                node_id: node.id,
            })
        }
        TreeAscendancyKind::Class { class, class_name } => {
            // Keep an already-selected ascendancy that uses the same nodes (for example PoE 2
            // Abyssal Lich, which uses the nodes of Lich).
            let already_on_tree = build.class.is_some_and(|current| {
                ascendancies.iter().any(|entry| {
                    entry.node_name == asc_name
                        && matches!(&entry.kind, TreeAscendancyKind::Class { class, .. } if *class == current)
                })
            });
            if already_on_tree {
                return None;
            }
            let node_id = (!is_variant_preview(node)).then_some(node.id);
            Some(ClassClickAction::ClassChange(PendingClassChange {
                class: *class,
                class_name: class_name.clone(),
                node_id,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_build::ClassPick;
    use pob_core::Game;
    use pob_data_gen::tree::{PassiveTreeData, VariantRequirement};
    use pob_fixtures::DesktopFixture;
    use pob_session::settings::bundled_data::development_data_dir;
    use pob_session::views::tree::nodes::{NodeChoice, TreeNodeKind, TreeNodeView};
    use pob_session::{BuildView, SessionKind, Sessions};

    use super::{ClassClickAction, select_class_of};
    use crate::header::PendingClassChange;
    use crate::tabs::tree::model::{TreeAscendancyInfo, TreeAscendancyKind, tree_ascendancies};

    const RANGER: ClassPick = ClassPick {
        class_id: 2,
        ascend_class_id: 0,
    };
    const LICH: ClassPick = ClassPick {
        class_id: 3,
        ascend_class_id: 1,
    };
    const ABYSSAL_LICH: ClassPick = ClassPick {
        class_id: 3,
        ascend_class_id: 2,
    };

    fn test_build(class: ClassPick) -> Result<BuildView, Box<dyn std::error::Error>> {
        let dir = DesktopFixture::new("class_click_test")?;
        let session = Sessions::new(dir.root(), pob_session::assets::AssetStore::default())
            .open(SessionKind::Window, Game::Poe1)
            .1;
        let mut view = session.new_build(Game::Poe1)?;
        view.class = Some(class);
        Ok(view)
    }

    fn node(id: u32) -> TreeNodeView {
        crate::tabs::tree::model::test_tree_node(id, TreeNodeKind::Normal, "Node")
    }

    fn witch_ascendancy(class: ClassPick) -> TreeAscendancyInfo {
        TreeAscendancyInfo {
            node_name: "Lich".to_owned(),
            kind: TreeAscendancyKind::Class {
                class,
                class_name: "Witch".to_owned(),
            },
        }
    }

    #[test]
    fn switches_class_keeps_shared_ascendancy_and_handles_variant_preview()
    -> Result<(), Box<dyn std::error::Error>> {
        let ascendancies = vec![
            witch_ascendancy(LICH),
            witch_ascendancy(ABYSSAL_LICH),
            TreeAscendancyInfo {
                node_name: "Warden".to_owned(),
                kind: TreeAscendancyKind::Bloodline { id: 4 },
            },
        ];

        // Class start click.
        let mut ranger_start = node(1);
        ranger_start.choice = Some(NodeChoice::Class {
            class_id: 2,
            class_name: "Ranger".to_owned(),
        });
        let witch = test_build(ABYSSAL_LICH)?;
        assert_eq!(
            select_class_of(&ranger_start, &ascendancies, &witch),
            Some(ClassClickAction::ClassChange(PendingClassChange {
                class: RANGER,
                class_name: "Ranger".to_owned(),
                node_id: None,
            }))
        );
        assert_eq!(
            select_class_of(&ranger_start, &ascendancies, &test_build(RANGER)?),
            None
        );

        // Shared-node ascendancy (Abyssal Lich clicking Lich node stays on Abyssal Lich).
        let mut lich_node = node(20);
        lich_node.ascendancy = true;
        lich_node.ascendancy_name = Some("Lich".to_owned());
        assert_eq!(select_class_of(&lich_node, &ascendancies, &witch), None);

        // Variant preview node changes ascendancy with node_id: None.
        lich_node.variant_requirement = Some(VariantRequirement {
            node_id: 19,
            effect_id: None,
        });
        assert_eq!(
            select_class_of(&lich_node, &ascendancies, &test_build(RANGER)?),
            Some(ClassClickAction::ClassChange(PendingClassChange {
                class: LICH,
                class_name: "Witch".to_owned(),
                node_id: None,
            }))
        );

        // Bloodline node selects secondary ascendancy.
        let mut bloodline = node(30);
        bloodline.ascendancy = true;
        bloodline.ascendancy_name = Some("Warden".to_owned());
        assert_eq!(
            select_class_of(&bloodline, &ascendancies, &witch),
            Some(ClassClickAction::Bloodline { id: 4, node_id: 30 })
        );
        Ok(())
    }

    /// On tree `3_30` the ascendancy `Raider` has the name `Warden`, and its nodes carry `Raider`.
    /// The nodes of the bloodline `Warden of the Maji` carry `Warden`.
    #[test]
    fn ascendancy_entries_use_the_node_key_of_the_ascendancy()
    -> Result<(), Box<dyn std::error::Error>> {
        let tree = PassiveTreeData::from_path(&development_data_dir().join("tree-poe1-3_30.json"))?;
        let entries = tree_ascendancies(&tree);
        let kind = |node_name: &str| {
            entries
                .iter()
                .find(|entry| entry.node_name == node_name)
                .map(|entry| entry.kind.clone())
        };
        assert_eq!(
            kind("Raider"),
            Some(TreeAscendancyKind::Class {
                class: ClassPick {
                    class_id: 2,
                    ascend_class_id: 1,
                },
                class_name: "Ranger".to_owned(),
            })
        );
        assert_eq!(
            kind("Warden"),
            Some(TreeAscendancyKind::Bloodline { id: 1 })
        );
        Ok(())
    }
}
