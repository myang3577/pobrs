//! The context menu of a socket group: main skill, the toggles, copy, duplicate, and delete.

use gpui::{ClipboardItem, Context};
use pob_session::views::skill_views::clipboard::format_skill_group;
use rubigo::{IconName, MenuItem};

use super::{SocketGroupsEvent, SocketGroupsList};
use crate::widgets::context_menu::{
    copy_entry, danger_entry, delete_key, duplicate_entry, join_groups, view_action, view_entry,
};

impl SocketGroupsList {
    /// The menu of socket group `index`. A group that an item grants has no copy and no delete.
    pub(crate) fn group_menu(&self, index: usize, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(build) = self.session.read(cx).build() else {
            return Vec::new();
        };
        let (Some(group), Ok(one_based)) = (build.skills.get(index), u32::try_from(index + 1))
        else {
            return Vec::new();
        };
        let granted = group.source.is_some();
        let full_dps = group.include_in_full_dps;
        let list = cx.entity().downgrade();
        let set_main = view_entry(
            "Set as main skill",
            IconName::Star,
            &list,
            move |list, _, cx| {
                list.session.update(cx, |session, cx| {
                    session.set_main_socket_group(one_based, cx);
                });
            },
        );
        let enabled = view_action("Enabled", &list, move |list, _, cx| {
            list.session
                .update(cx, |session, cx| session.toggle_skill_group(index, cx));
        });
        let full_dps_entry = view_action("Include in Full DPS", &list, move |list, _, cx| {
            list.session.update(cx, |session, cx| {
                session.set_skill_group_full_dps(index, !full_dps, cx);
            });
        });
        let copy = copy_entry(&list, move |list, _, cx| list.copy_group_at(index, cx));
        let duplicate = duplicate_entry(&list, move |_, _, cx| {
            cx.emit(SocketGroupsEvent::Duplicate(index));
        });
        let delete = danger_entry("Delete", &list, move |_, _, cx| {
            cx.emit(SocketGroupsEvent::RequestDelete(index));
        });
        join_groups([
            vec![set_main.checked(build.main_socket_group == one_based)],
            vec![
                enabled.checked(group.enabled),
                full_dps_entry.checked(full_dps && group.enabled),
            ],
            vec![copy.disabled(granted), duplicate.disabled(granted)],
            vec![delete.shortcut(delete_key()).disabled(granted)],
        ])
    }

    /// Copies socket group `index`. A group that an item grants has no copy.
    pub(crate) fn copy_group_at(&self, index: usize, cx: &mut Context<Self>) {
        let text = self
            .session
            .read(cx)
            .build()
            .and_then(|b| b.skills.get(index))
            .filter(|group| group.source.is_none())
            .map(format_skill_group);
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }
}
