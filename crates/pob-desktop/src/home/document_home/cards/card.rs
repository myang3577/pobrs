//! One card of a [`DocumentHome`].

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Context, ElementId, MouseButton, Pixels, Role, SharedString, div,
    prelude::*, px,
};
use jiff::ZonedDateTime;
use pob_core::Game;
use rubigo::{Icon, IconName, TextTooltip, Theme, outline};

use super::super::age::{age_label, date_label};
use super::super::{DocumentDrag, DocumentHome};
use super::document_entry;
use crate::dialogs::form_helpers::track_selected_bounds;
use crate::header::game_metadata::{game_color, game_emblem, game_label};
use crate::header::{Portrait, render_portrait};
use crate::widgets::context_menu::object_menu;
use crate::widgets::document_list::rules::{folder_of, join_path, name_of};
use crate::widgets::input::pointer;
use crate::widgets::sets::DragGhost;

const ART_PX: f32 = 68.;
/// The space between the art and the text.
const ART_GAP_PX: f32 = 14.;
const CARD_PADDING_PX: f32 = 12.;
/// The height of a card: its art, its padding, and its border.
pub(super) const CARD_HEIGHT_PX: f32 = ART_PX + 2. * CARD_PADDING_PX + 2.;

/// The picture of a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardArt {
    /// The portrait of a class or ascendancy. `None` until its art loads, or when it has no art.
    Portrait(Option<Portrait>),
    /// An icon in the color of the game.
    Icon(IconName),
}

/// The size of the emblem of the game.
const EMBLEM_PX: f32 = 16.;

/// What a card shows of a saved document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentCard {
    /// The path of the document.
    pub path: String,
    /// The game of the document. `None` for a file that is not a document of the page.
    pub game: Option<Game>,
    /// The text after the game, such as `level 98 Deadeye`.
    pub detail: String,
    /// The time of the last change, in milliseconds after 1970.
    pub modified: Option<u64>,
    /// The window has this document open.
    pub is_open: bool,
    /// The picture at the left.
    pub art: CardArt,
}

impl DocumentCard {
    /// The last line: `Currently open` or the time since the last change, and the folder of the
    /// document when it is below `open_folder`.
    fn note(&self, open_folder: &str, now: &ZonedDateTime) -> String {
        let time = if self.is_open {
            Some("Currently open".to_owned())
        } else {
            self.modified.and_then(|modified| age_label(modified, now))
        };
        let folder = folder_of(&self.path)
            .strip_prefix(&join_path(open_folder, ""))
            .filter(|folder| !folder.is_empty());
        match (time, folder) {
            (Some(time), Some(folder)) => format!("{time}, in {folder}"),
            (None, Some(folder)) => format!("In {folder}"),
            (time, None) => time.unwrap_or_default(),
        }
    }

    /// The game and the detail in one line.
    fn subject(&self) -> String {
        match self.game {
            Some(game) => format!("{}, {}", game_label(game), self.detail),
            None => self.detail.clone(),
        }
    }

    /// The full path and the date of the last change.
    fn tooltip(&self, now: &ZonedDateTime) -> String {
        let date = self
            .modified
            .and_then(|modified| date_label(modified, now.time_zone()));
        match date {
            Some(date) => format!("{}, changed {date}", self.path),
            None => self.path.clone(),
        }
    }
}

/// The place and the state of a card.
pub(super) struct CardState {
    pub(super) position: usize,
    pub(super) is_selected: bool,
    pub(super) is_cut: bool,
    /// The card shows the focus ring of the cards area.
    pub(super) has_ring: bool,
    /// Takes the bounds of the selected card, where its menu opens from the keyboard.
    pub(super) bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
}

/// Renders `card`. A click selects it, and a double click opens its document.
pub(super) fn render_card<H: DocumentHome>(
    home: &H,
    card: &DocumentCard,
    state: CardState,
    now: &ZonedDateTime,
    cx: &Context<H>,
) -> impl IntoElement + use<H> {
    let theme = Theme::get(cx);
    let id = format!("{}-card-{}", H::LABELS.id_prefix, state.position);
    let menu_id = ElementId::Name(format!("{id}-menu").into());
    let name = SharedString::from(name_of(&card.path).to_owned());
    let note = card.note(home.open_folder(), now);
    let tooltip = SharedString::from(card.tooltip(now));
    let selector = id.clone();
    let border = if card.is_open {
        theme.colors.accent
    } else {
        theme.colors.hairline
    };
    let hover = theme.colors.border_strong;
    let entry = document_entry(&card.path);
    let click_path = card.path.clone();
    let press_path = card.path.clone();
    let element = div()
        .id(ElementId::Name(id.into()))
        .debug_selector(move || selector)
        .role(Role::ListBoxOption)
        .aria_label(format!("{name}, {}, {note}", card.subject()))
        .aria_selected(state.is_selected)
        .relative()
        .size_full()
        .flex()
        .items_center()
        .gap(px(ART_GAP_PX))
        .p(px(CARD_PADDING_PX))
        .overflow_hidden()
        .rounded(theme.border.panel_radius)
        .border(theme.border.width)
        .border_color(border)
        .bg(theme.colors.surface)
        .cursor_pointer()
        .when(state.is_selected, |card| {
            card.bg(theme.colors.surface.blend(theme.colors.selection_fill))
        })
        .when(!state.is_selected && !card.is_open, |card| {
            card.hover(move |style| style.border_color(hover))
        })
        .when(state.has_ring, |card| {
            card.shadow(outline(theme.colors.accent, theme.border.focus_width))
        })
        .when(state.is_cut, |card| {
            card.opacity(theme.controls.disabled_opacity)
        })
        .tooltip(move |_, cx| {
            let text = tooltip.clone();
            cx.new(|_| TextTooltip(text)).into()
        })
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                window.focus(&this.list_state().focus, cx);
                this.select_document(&click_path, cx);
                if event.click_count() == 2 {
                    this.open_row(document_entry(&click_path), cx);
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event, window, cx| {
                window.focus(&this.list_state().focus, cx);
                if pointer::pressed(event, cx).button == MouseButton::Left {
                    cx.stop_propagation();
                    this.select_document(&press_path, cx);
                }
            }),
        )
        .on_drag(DocumentDrag(entry.clone()), {
            let name = name.clone();
            move |_, _, _, cx| {
                let name = name.clone();
                cx.new(|_| DragGhost(name))
            }
        })
        .child(render_art(card, theme))
        .child(render_text(card, name, note, theme));
    let view = cx.entity().downgrade();
    object_menu(
        menu_id,
        track_selected_bounds(element, state.bounds),
        move |_, cx| {
            view.update(cx, |this, cx| this.row_menu(entry.clone(), cx))
                .unwrap_or_default()
        },
    )
    .size_full()
}

fn render_art(card: &DocumentCard, theme: &Theme) -> AnyElement {
    match &card.art {
        CardArt::Portrait(portrait) => {
            render_portrait(portrait.as_ref(), ART_PX, theme).into_any_element()
        }
        CardArt::Icon(icon) => {
            let color = card.game.map_or(theme.colors.text_dim, game_color);
            render_portrait(None, ART_PX, theme)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(*icon).size(px(32.)).color(color))
                .into_any_element()
        }
    }
}

fn render_text(
    card: &DocumentCard,
    name: SharedString,
    note: String,
    theme: &Theme,
) -> impl IntoElement + use<> {
    let line = || {
        div()
            .w_full()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
    };
    let detail = match card.game {
        Some(_) => format!(", {}", card.detail),
        None => card.detail.clone(),
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(theme.space.xxs)
        .child(
            line()
                .font_family(theme.text.heading_family.clone())
                .font_weight(theme.text.section_weight)
                .text_size(theme.text.toast_title)
                .text_color(theme.colors.text)
                .child(name),
        )
        .child(
            div()
                .flex()
                .w_full()
                .min_w_0()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .children(card.game.map(|game| {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .text_color(game_color(game))
                        .child(game_emblem(game, EMBLEM_PX))
                        .child(game_label(game))
                }))
                .child(line().child(detail)),
        )
        .child(
            line()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(note),
        )
}

#[cfg(test)]
mod tests {
    use jiff::ZonedDateTime;
    use pob_core::Game;
    use rubigo::IconName;

    use super::{CardArt, DocumentCard};

    fn card(path: &str, is_open: bool, modified: Option<u64>) -> DocumentCard {
        DocumentCard {
            path: path.to_owned(),
            game: Some(Game::Poe1),
            detail: "level 98 Deadeye".to_owned(),
            modified,
            is_open,
            art: CardArt::Icon(IconName::File),
        }
    }

    #[test]
    fn the_note_has_the_time_and_the_folder_below_the_open_folder() {
        let now: Result<ZonedDateTime, _> = "2025-12-23T14:05:00[UTC]".parse();
        let Ok(now) = now else {
            unreachable!("the time is valid");
        };
        let changed = Some(1_766_239_500_000);
        let old = card("Boss/Old/Uber", false, changed);
        assert_eq!(old.note("", &now), "3 days ago, in Boss/Old");
        assert_eq!(old.note("Boss", &now), "3 days ago, in Old");
        assert_eq!(old.note("Boss/Old", &now), "3 days ago");
        assert_eq!(
            card("Boss/Uber", true, changed).note("", &now),
            "Currently open, in Boss"
        );
        assert_eq!(card("Boss/Uber", false, None).note("", &now), "In Boss");
        assert_eq!(card("Uber", false, None).note("", &now), "");
        assert_eq!(old.subject(), "PoE 1, level 98 Deadeye");
        assert_eq!(old.tooltip(&now), "Boss/Old/Uber, changed 2025-12-20 14:05");
    }
}
