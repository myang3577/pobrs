//! Clicking a class start, ascendancy, or `PoE` 1 bloodline node on the passive tree.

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
    if let Some(NodeChoice::Class { class_name }) = &node.choice {
        if build.class_name.as_deref() == Some(class_name.as_str()) {
            return None;
        }
        return Some(ClassClickAction::ClassChange(PendingClassChange {
            class_name: class_name.clone(),
            ascendancy_name: None,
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
        TreeAscendancyKind::Class { class_name } => {
            // Keep an already-selected ascendancy that shares the same node tree (for example
            // PoE 2 Abyssal Lich sharing Lich's nodes).
            let already_on_tree = build.class_name.as_deref() == Some(class_name.as_str())
                && build.ascend_class_name.as_deref().is_some_and(|current| {
                    current == clicked.name
                        || ascendancies.iter().any(|entry| {
                            entry.name == current
                                && entry.node_name == asc_name
                                && matches!(
                                    &entry.kind,
                                    TreeAscendancyKind::Class { class_name: c } if c == class_name
                                )
                        })
                });
            if already_on_tree {
                return None;
            }
            let node_id = (!is_variant_preview(node)).then_some(node.id);
            Some(ClassClickAction::ClassChange(PendingClassChange {
                class_name: class_name.clone(),
                ascendancy_name: Some(clicked.name.clone()),
                node_id,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_data_gen::tree::VariantRequirement;
    use pob_fixtures::DesktopFixture;
    use pob_session::views::tree::nodes::{NodeChoice, TreeNodeKind, TreeNodeView};
    use pob_session::{BuildView, SessionKind, Sessions};

    use super::{ClassClickAction, select_class_of};
    use crate::header::PendingClassChange;
    use crate::tabs::tree::model::{TreeAscendancyInfo, TreeAscendancyKind};

    fn test_build(
        class_name: &str,
        ascendancy: Option<&str>,
    ) -> Result<BuildView, Box<dyn std::error::Error>> {
        let dir = DesktopFixture::new("class_click_test")?;
        let session = Sessions::new(dir.root(), pob_session::assets::AssetStore::default())
            .open(SessionKind::Window, Game::Poe1)
            .1;
        let mut view = session.new_build(Game::Poe1)?;
        view.class_name = Some(class_name.to_owned());
        view.ascend_class_name = ascendancy.map(str::to_owned);
        Ok(view)
    }

    fn node(id: u32) -> TreeNodeView {
        crate::tabs::tree::model::test_tree_node(id, TreeNodeKind::Normal, "Node")
    }

    #[test]
    fn switches_class_keeps_shared_ascendancy_and_handles_variant_preview()
    -> Result<(), Box<dyn std::error::Error>> {
        let ascendancies = vec![
            TreeAscendancyInfo {
                name: "Lich".to_owned(),
                node_name: "Lich".to_owned(),
                kind: TreeAscendancyKind::Class {
                    class_name: "Witch".to_owned(),
                },
            },
            TreeAscendancyInfo {
                name: "Abyssal Lich".to_owned(),
                node_name: "Lich".to_owned(),
                kind: TreeAscendancyKind::Class {
                    class_name: "Witch".to_owned(),
                },
            },
            TreeAscendancyInfo {
                name: "Warden".to_owned(),
                node_name: "Warden".to_owned(),
                kind: TreeAscendancyKind::Bloodline { id: 4 },
            },
        ];

        // Class start click.
        let mut ranger_start = node(1);
        ranger_start.choice = Some(NodeChoice::Class {
            class_name: "Ranger".to_owned(),
        });
        let witch = test_build("Witch", Some("Abyssal Lich"))?;
        assert_eq!(
            select_class_of(&ranger_start, &ascendancies, &witch),
            Some(ClassClickAction::ClassChange(PendingClassChange {
                class_name: "Ranger".to_owned(),
                ascendancy_name: None,
                node_id: None,
            }))
        );
        assert_eq!(
            select_class_of(&ranger_start, &ascendancies, &test_build("Ranger", None)?),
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
            select_class_of(&lich_node, &ascendancies, &test_build("Ranger", None)?),
            Some(ClassClickAction::ClassChange(PendingClassChange {
                class_name: "Witch".to_owned(),
                ascendancy_name: Some("Lich".to_owned()),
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
}
