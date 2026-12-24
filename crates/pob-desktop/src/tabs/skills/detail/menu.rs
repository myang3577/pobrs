//! The "..." menu of the selected socket group: the commands that the panel has no control for.

use gpui::Context;
use pob_build::OptimizeSockets;
use pob_core::Game;
use pob_session::views::skill_views::SkillGroupView;
use rubigo::{IconName, MenuItem};

use super::{SkillGroupDetail, SkillGroupDetailEvent};
use crate::tabs::skills::dialogs::SkillsDialog;
use crate::widgets::context_menu::{danger_entry, join_groups, view_entry};

impl SkillGroupDetail {
    /// The entries of the menu. A group that an item grants has a count, but no imbued support,
    /// and it cannot be deleted.
    pub(crate) fn more_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let build = self.session.read(cx).build();
        let Some((index, build)) = self.selected_index.zip(build) else {
            return Vec::new();
        };
        let Some(group) = build.skills.get(index) else {
            return Vec::new();
        };
        let granted = group.source.is_some();
        let dialog = |label, icon, dialog| {
            let detail = cx.entity().downgrade();
            view_entry(label, icon, &detail, move |_: &mut Self, _, cx| {
                cx.emit(SkillGroupDetailEvent::OpenDialog(dialog));
            })
        };
        let mut group_entries = vec![dialog(
            "Rename...",
            IconName::Pencil,
            SkillsDialog::Rename(index),
        )];
        match build.game {
            Game::Poe1 => {
                if !granted {
                    group_entries.push(dialog(
                        "Imbued support...",
                        IconName::Gem,
                        SkillsDialog::Imbued(index),
                    ));
                }
                group_entries.extend(Self::optimize_entry(index, group, cx));
            }
            Game::Poe2 => group_entries.push(dialog(
                "Weapon sets...",
                IconName::Swords,
                SkillsDialog::WeaponSets(index),
            )),
        }
        if granted {
            group_entries.push(dialog(
                "Set count...",
                IconName::Calculator,
                SkillsDialog::Count {
                    group_index: index,
                    gem_index: None,
                },
            ));
        }
        let detail = cx.entity().downgrade();
        let new_set = view_entry(
            "New skill set",
            IconName::Plus,
            &detail,
            |_: &mut Self, _, cx| cx.emit(SkillGroupDetailEvent::NewSkillSet),
        );
        let manage_sets = view_entry(
            "Manage skill sets...",
            IconName::Layers,
            &detail,
            |_: &mut Self, _, cx| cx.emit(SkillGroupDetailEvent::ManageSkillSets),
        );
        let delete = danger_entry("Delete", &detail, move |_: &mut Self, _, cx| {
            cx.emit(SkillGroupDetailEvent::RequestDelete(index));
        });
        join_groups([
            group_entries,
            vec![
                dialog(
                    "Gem options...",
                    IconName::SlidersHorizontal,
                    SkillsDialog::GemOptions,
                ),
                new_set,
                manage_sets,
            ],
            vec![delete.disabled(granted)],
        ])
    }

    /// Rebuilds the sockets of the item for the gems of its groups.
    fn optimize_entry(
        index: usize,
        group: &SkillGroupView,
        cx: &Context<Self>,
    ) -> Option<MenuItem> {
        let detail = cx.entity().downgrade();
        (group.optimize_sockets != OptimizeSockets::Hidden).then(|| {
            view_entry(
                "Optimize sockets",
                IconName::Link,
                &detail,
                move |detail: &mut Self, _, cx| {
                    detail
                        .session
                        .update(cx, |session, cx| session.optimize_sockets(index, cx));
                },
            )
            .disabled(group.optimize_sockets == OptimizeSockets::Disabled)
        })
    }
}
