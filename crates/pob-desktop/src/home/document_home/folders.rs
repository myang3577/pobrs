//! The folder chips of a [`DocumentHome`]: "All" and the folders of the top level, and one row
//! more with the child folders of each level of the open folder. A chip opens its folder, takes a
//! dropped card or chip, and has the keys and the context menu of its folder.

use gpui::{
    App, Context, ElementId, KeyDownEvent, Role, SharedString, Stateful, div, prelude::*, px,
};
use rubigo::{FocusableRow, Icon, IconName, Theme};

use super::{DocumentDrag, DocumentHome};
use crate::actions::CopyObject;
use crate::widgets::context_menu::object_menu;
use crate::widgets::document_list::rules::{
    breadcrumbs, can_move_to, compare_natural, folder_of, is_self_or_descendant, name_of,
};
use crate::widgets::document_list::{EntryId, EntryKind};
use crate::widgets::sets::DragGhost;

/// The largest height of the chips, about four rows. More rows scroll.
const CHIPS_MAX_HEIGHT_PX: f32 = 152.;

/// The rows of chips for the open folder `open`: the folders of the top level, then the child
/// folders of each level of `open` that has any. Each row is in natural order.
fn folder_rows<'a>(folders: &[&'a str], open: &str) -> Vec<Vec<&'a str>> {
    breadcrumbs("", open)
        .into_iter()
        .map(|(_, parent)| {
            let mut row: Vec<&str> = folders
                .iter()
                .copied()
                .filter(|folder| folder_of(folder) == parent)
                .collect();
            row.sort_by(|left, right| compare_natural(left, right));
            row
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// Renders the rows of folder chips. A library without folders shows none.
pub(super) fn render_folders<H: DocumentHome>(
    home: &H,
    cx: &Context<H>,
) -> Option<impl IntoElement + use<H>> {
    let theme = Theme::get(cx);
    let prefix = H::LABELS.id_prefix;
    let folders = home.folder_paths();
    let rows = folder_rows(&folders, home.open_folder());
    if rows.is_empty() {
        return None;
    }
    let rows = rows.into_iter().enumerate().map(|(level, row)| {
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(theme.space.md)
            .when(level == 0, |el| el.child(render_chip(home, "", cx)))
            .children(row.into_iter().map(|folder| render_chip(home, folder, cx)))
    });
    Some(
        div()
            .id(ElementId::Name(format!("{prefix}-folders").into()))
            .debug_selector(move || format!("{prefix}-folders"))
            .flex()
            .flex_none()
            .flex_col()
            .gap(theme.space.md)
            .max_h(px(CHIPS_MAX_HEIGHT_PX))
            .overflow_y_scroll()
            .children(rows),
    )
}

fn folder_entry(path: &str) -> EntryId {
    EntryId {
        kind: EntryKind::Folder,
        path: path.to_owned(),
    }
}

/// The chip of `folder`, or the "All" chip for the root folder.
fn render_chip<H: DocumentHome>(
    home: &H,
    folder: &str,
    cx: &Context<H>,
) -> impl IntoElement + use<H> {
    let prefix = H::LABELS.id_prefix;
    let open = home.open_folder();
    let is_cut = home.is_cut(&folder_entry(folder));
    let chip = chip_shape(
        format!("{prefix}-folder:{folder}"),
        folder,
        &ChipState {
            is_open: folder == open,
            is_parent: !folder.is_empty() && is_self_or_descendant(folder, open),
            is_cut,
        },
        cx,
    );
    let click_path = folder.to_owned();
    let check_path = folder.to_owned();
    let drop_path = folder.to_owned();
    let accent = Theme::get(cx).colors.accent;
    let mut chip = chip
        .on_click(cx.listener(move |this, _, _, cx| this.show_folder(click_path.clone(), cx)))
        .can_drop(move |dragged, _, _| {
            dragged
                .downcast_ref::<DocumentDrag>()
                .is_some_and(|drag| can_move_to(&drag.0, &check_path))
        })
        .drag_over::<DocumentDrag>(move |style, _, _, _| style.border_color(accent))
        .on_drop(cx.listener(move |this, drag: &DocumentDrag, window, cx| {
            cx.stop_propagation();
            this.move_row_to_folder(drag.0.clone(), &drop_path, window, cx);
        }));
    let entry = folder_entry(folder);
    if !folder.is_empty() {
        let name = SharedString::from(name_of(folder).to_owned());
        let copied = entry.clone();
        let keyed = entry.clone();
        chip = chip
            .on_drag(DocumentDrag(entry.clone()), move |_, _, _, cx| {
                let name = name.clone();
                cx.new(|_| DragGhost(name))
            })
            .on_action(cx.listener(move |this, _: &CopyObject, _, cx| {
                this.set_clipboard(false, copied.clone(), cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if this.edit_with_key(&keyed, event, window, cx) {
                    cx.stop_propagation();
                }
            }));
    }
    let view = cx.entity().downgrade();
    object_menu(
        ElementId::Name(format!("{prefix}-folder-menu:{folder}").into()),
        chip,
        move |_, cx| {
            view.update(cx, |this, cx| {
                if entry.path.is_empty() {
                    this.top_folder_menu(cx)
                } else {
                    this.row_menu(entry.clone(), cx)
                }
            })
            .unwrap_or_default()
        },
    )
}

/// What a chip shows of its folder.
struct ChipState {
    is_open: bool,
    /// The open folder is in this folder.
    is_parent: bool,
    is_cut: bool,
}

fn chip_shape(id: String, folder: &str, state: &ChipState, cx: &App) -> Stateful<gpui::Div> {
    let theme = Theme::get(cx);
    let (label, aria_label) = if folder.is_empty() {
        ("All".to_owned(), "All folders".to_owned())
    } else {
        (name_of(folder).to_owned(), format!("Folder {folder}"))
    };
    let button = &theme.controls.button.bg;
    let (bg, hover, text) = if state.is_open {
        let primary = &theme.controls.primary_button;
        (primary.bg.normal, primary.bg.hover, primary.text.normal)
    } else if state.is_parent {
        (button.selected, button.hover, theme.colors.text)
    } else {
        (button.normal, button.hover, theme.colors.text)
    };
    let selector = id.clone();
    div()
        .id(ElementId::Name(id.into()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(aria_label)
        .aria_selected(state.is_open)
        .focusable_row(theme)
        .flex()
        .flex_none()
        .items_center()
        .gap(theme.space.sm)
        .max_w(px(260.))
        .px(theme.space.lg)
        .py(theme.space.xs)
        .rounded_full()
        .border(theme.border.width)
        .border_color(gpui::transparent_black())
        .bg(bg)
        .text_color(text)
        .text_size(theme.text.compact)
        .when(state.is_open, |chip| {
            chip.font_weight(theme.text.section_weight)
        })
        .when(state.is_cut, |chip| {
            chip.opacity(theme.controls.disabled_opacity)
        })
        .hover(move |style| style.bg(hover))
        .cursor_pointer()
        .child(
            Icon::new(IconName::FolderOpen)
                .size(theme.text.size)
                .color(text),
        )
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
}

#[cfg(test)]
mod tests {
    use super::folder_rows;

    #[test]
    fn each_level_of_the_open_folder_has_a_row_of_its_child_folders() {
        let folders = [
            "Acts",
            "Boss",
            "Boss/Uber 10",
            "Boss/Uber 9",
            "Boss/Uber 9/Old",
        ];
        assert_eq!(folder_rows(&folders, ""), [vec!["Acts", "Boss"]]);
        assert_eq!(folder_rows(&folders, "Acts"), [vec!["Acts", "Boss"]]);
        assert_eq!(
            folder_rows(&folders, "Boss/Uber 9"),
            [
                vec!["Acts", "Boss"],
                vec!["Boss/Uber 9", "Boss/Uber 10"],
                vec!["Boss/Uber 9/Old"],
            ]
        );
        assert_eq!(folder_rows(&[], ""), [] as [Vec<&str>; 0]);
    }
}
