//! The context menu of a gem: the gem picker, the count, the toggle, the `PoE` 2 note, copy, the
//! wiki page, and remove.

use gpui::{ClipboardItem, Context};
use pob_core::Game;
use pob_session::views::skill_views::clipboard::format_skill_group;
use pob_session::views::skill_views::display::has_gem_count;
use pob_session::views::skill_views::{GemView, SkillGroupView};
use rubigo::{IconName, MenuItem};

use super::{GemRowControls, OpenGemNote};
use crate::tabs::skills::detail::SkillGroupDetailEvent;
use crate::tabs::skills::dialogs::SkillsDialog;
use crate::widgets::context_menu::wiki::gem_page;
use crate::widgets::context_menu::{
    danger_entry, join_groups, view_action, view_entry, wiki_entry,
};

impl GemRowControls {
    /// The menu of the gem of the row. The empty row has the gem picker only. A gem that an item
    /// grants has no toggle and no remove.
    pub(crate) fn gem_menu(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let (gi, idx) = (self.group_index, self.gem_index);
        let row = cx.entity().downgrade();
        let granted = self.gem.as_ref().is_some_and(|gem| gem.is_granted);
        let choose = view_entry("Choose gem...", IconName::Gem, &row, |row, window, cx| {
            row.select.update(cx, |select, cx| select.open(window, cx));
        })
        .disabled(granted);
        let Some(gem) = &self.gem else {
            return vec![choose];
        };
        let session = self.session.read(cx);
        let game = session.active_game();
        let copy_text = session
            .build()
            .and_then(|build| build.skills.get(gi))
            .map(|group| gem_copy_text(group, gem));
        let enabled = view_action("Enabled", &row, move |row, _, cx| {
            row.session
                .update(cx, |session, cx| session.toggle_gem(gi, idx, cx));
        });
        let count = has_gem_count(gem).then(|| {
            view_entry(
                "Set count...",
                IconName::Calculator,
                &row,
                move |_, _, cx| {
                    cx.emit(SkillGroupDetailEvent::OpenDialog(SkillsDialog::Count {
                        group_index: gi,
                        gem_index: Some(idx),
                    }));
                },
            )
        });
        let note = (game == Game::Poe2).then(|| {
            let name = gem.name_spec.clone();
            view_entry(
                "Add note...",
                IconName::StickyNote,
                &row,
                move |_, _, cx| {
                    cx.emit(SkillGroupDetailEvent::OpenGemNote(OpenGemNote {
                        group_index: gi,
                        gem_index: idx,
                        name: name.clone(),
                    }));
                },
            )
        });
        let copy = MenuItem::action("Copy", move |_, cx| {
            if let Some(text) = &copy_text {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            }
        })
        .icon(IconName::Copy);
        let remove = danger_entry("Remove", &row, move |row, _, cx| {
            row.session
                .update(cx, |session, cx| session.remove_gem(gi, idx, cx));
        });
        join_groups([
            vec![enabled.checked(gem.enabled).disabled(granted)],
            [Some(choose), count, note].into_iter().flatten().collect(),
            vec![copy],
            vec![wiki_entry(
                game,
                &gem_page(game, &gem.name_spec, gem.is_support),
            )],
            vec![remove.disabled(granted)],
        ])
    }
}

/// The text of a socket group with `gem` alone, which Paste adds as a new group.
fn gem_copy_text(group: &SkillGroupView, gem: &GemView) -> String {
    let single = SkillGroupView {
        label: None,
        slot: None,
        weapon_sets: None,
        gems: vec![gem.clone()],
        ..group.clone()
    };
    format_skill_group(&single)
}
