//! The popup of a passive node with options, as in the game: the tooltip of the node beside it,
//! with the options as rows that a click picks.

use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, Deferred, Div, FontWeight, IntoElement, MouseButton, Pixels,
    RenderOnce, Role, SharedString, Stateful, Window, anchored, deferred, div, img, point,
    prelude::*, px, rgba,
};
use pob_data_gen::assets::GameAssetManifest;
use rubigo::{FocusableRow, Theme};

use super::{HeaderSlices, header_frame, tooltip_frame};
use crate::assets::asset_path;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::keywords::KeywordText;

/// The space between the popup and the edges of the window.
const WINDOW_MARGIN: f32 = 8.;
/// The space between the popup and its node.
const NODE_GAP: f32 = 8.;
/// The largest width of the popup.
const MAX_WIDTH: f32 = 480.;
/// The popup shows over the page and under the dialogs.
const LAYER: usize = rubigo::layers::MODAL - 1;
/// The size of the ring before an option.
const RING_SIZE: f32 = 26.;
/// The hover group of a row, which lights its ring.
const ROW_GROUP: &str = "choice-row";

/// Whether an option can be picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChoiceState {
    /// A click picks the option.
    Free,
    /// The node has the option.
    Chosen,
    /// Another node has the option, so this node cannot have it.
    Taken,
}

/// A stat line of an option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChoiceLine {
    pub(crate) text: String,
    /// Whether the calculation supports the line.
    pub(crate) supported: bool,
}

/// An option of the node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChoiceRow {
    /// The name, when it differs from the name of the node.
    pub(crate) name: Option<String>,
    pub(crate) lines: Vec<ChoiceLine>,
    pub(crate) state: ChoiceState,
}

impl ChoiceRow {
    /// The text of the option for assistive technology.
    pub(crate) fn label(&self) -> String {
        let lines = self.lines.iter().map(|line| line.text.as_str());
        let text: Vec<&str> = self.name.as_deref().into_iter().chain(lines).collect();
        let text = text.join(", ");
        if self.state == ChoiceState::Taken {
            format!("{text}, taken by another mastery")
        } else {
            text
        }
    }
}

/// The rings before the options, which only the masteries and the Atlas of `PoE` 1 have.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ChoiceRings {
    free: SharedString,
    hovered: SharedString,
    chosen: SharedString,
    taken: SharedString,
}

impl ChoiceRings {
    fn of(manifest: &GameAssetManifest) -> Option<Self> {
        let ring = |state: &str| {
            let path = manifest
                .ui_icons
                .get(&format!("masterypassivepopupframe{state}"))?;
            Some(SharedString::from(asset_path(manifest.game, path)))
        };
        Some(Self {
            free: ring("unallocated")?,
            hovered: ring("unallocatedselected")?,
            chosen: ring("allocated")?,
            taken: ring("unavailable")?,
        })
    }

    fn render(&self, state: ChoiceState) -> Div {
        let ring = |path: &SharedString| img(path.clone()).absolute().inset_0().size_full();
        let own = match state {
            ChoiceState::Free => &self.free,
            ChoiceState::Chosen => &self.chosen,
            ChoiceState::Taken => &self.taken,
        };
        div()
            .relative()
            .flex_none()
            .size(px(RING_SIZE))
            .child(ring(own))
            .when(state == ChoiceState::Free, |el| {
                el.child(
                    ring(&self.hovered)
                        .opacity(0.)
                        .group_hover(ROW_GROUP, |style| style.opacity(1.)),
                )
            })
    }
}

/// The in-game art of the popup of a node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ChoiceArt {
    header: Option<HeaderSlices>,
    rings: Option<ChoiceRings>,
}

impl ChoiceArt {
    /// The art in `manifest`, with the header art `header` of the node.
    pub(crate) fn new(manifest: Option<&GameAssetManifest>, header: Option<HeaderSlices>) -> Self {
        Self {
            header,
            rings: manifest.and_then(ChoiceRings::of),
        }
    }
}

/// A side of the node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// The side of the bounds `node` for the popup: the right, or the left when only the left has the
/// space in a window of width `window`.
fn side(node: Bounds<Pixels>, window: Pixels) -> Side {
    let space = px(MAX_WIDTH + NODE_GAP + WINDOW_MARGIN);
    if node.right() + space > window && node.left() >= space {
        Side::Left
    } else {
        Side::Right
    }
}

/// `card` at `side` of the bounds `node`.
fn beside(node: Bounds<Pixels>, side: Side, card: impl IntoElement) -> Deferred {
    let (anchor, x) = match side {
        Side::Left => (Anchor::TopRight, node.left() - px(NODE_GAP)),
        Side::Right => (Anchor::TopLeft, node.right() + px(NODE_GAP)),
    };
    deferred(
        anchored()
            .anchor(anchor)
            .position(point(x, node.center().y))
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(card),
    )
}

type PickHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type HoverHandler = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;
type CloseHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// The popup of a passive node with options.
#[derive(IntoElement)]
#[must_use]
pub(crate) struct ChoicePopup {
    id: &'static str,
    name: SharedString,
    art: ChoiceArt,
    rows: Vec<ChoiceRow>,
    node: Bounds<Pixels>,
    on_pick: PickHandler,
    on_hover: Option<HoverHandler>,
    on_close: CloseHandler,
    footer: Option<AnyElement>,
    aside: Option<AnyElement>,
}

impl ChoicePopup {
    /// The popup of the node `name` with the options `rows`, beside the bounds `node` in the
    /// window. `on_pick` gets the index of a picked option, and `on_close` runs on a click outside.
    pub(crate) fn new(
        id: &'static str,
        name: impl Into<SharedString>,
        rows: Vec<ChoiceRow>,
        node: Bounds<Pixels>,
        on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            art: ChoiceArt::default(),
            rows,
            node,
            on_pick: Rc::new(on_pick),
            on_hover: None,
            on_close: Box::new(on_close),
            footer: None,
            aside: None,
        }
    }

    /// Draws the popup in the in-game art.
    pub(crate) fn art(mut self, art: ChoiceArt) -> Self {
        self.art = art;
        self
    }

    /// Runs `on_hover` with the index of an option when the pointer enters or leaves it.
    pub(crate) fn on_hover(
        mut self,
        on_hover: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover = Some(Rc::new(on_hover));
        self
    }

    /// Shows `footer` under the options.
    pub(crate) fn footer(mut self, footer: Option<AnyElement>) -> Self {
        self.footer = footer;
        self
    }

    /// Shows `aside` in its own card at the other side of the node. The options do not move when it
    /// appears.
    pub(crate) fn aside(mut self, aside: Option<AnyElement>) -> Self {
        self.aside = aside;
        self
    }

    fn render_row(&self, index: usize, row: &ChoiceRow, theme: &Theme) -> Stateful<Div> {
        let selector = format!("{}-{index}", self.id);
        let rings = self.art.rings.as_ref();
        let chosen = row.state == ChoiceState::Chosen;
        let text_color = if row.state == ChoiceState::Taken {
            theme.colors.text_muted
        } else {
            colors::tone_color(Some("magic"), theme.colors.text)
        };
        let lines = row.lines.iter().enumerate().map(|(line_ix, line)| {
            div()
                .when(!line.supported, |el| el.text_color(colors::danger()))
                .child(KeywordText::new(
                    SharedString::from(format!("{selector}-line-{line_ix}")),
                    line.text.clone(),
                ))
        });
        let text = div()
            .min_w_0()
            .flex()
            .flex_col()
            .when(rings.is_none(), |el| el.items_center().text_center())
            .text_color(text_color)
            .children(row.name.as_ref().map(|name| {
                div()
                    .text_color(theme.colors.text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.clone())
            }))
            .children(lines);
        let element = div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .aria_label(row.label())
            .group(ROW_GROUP)
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(4.))
            .when(rings.is_none(), |el| {
                el.justify_center().bg(if chosen {
                    theme.colors.selection_fill
                } else {
                    rgba(0x0000_0059).into()
                })
            })
            .children(rings.map(|rings| rings.render(row.state)))
            .child(text);
        if row.state == ChoiceState::Taken {
            return element.role(Role::Label);
        }
        let on_pick = Rc::clone(&self.on_pick);
        element
            .toggle_button(chosen)
            .focusable_row(theme)
            .cursor_pointer()
            .hover(|style| style.bg(rgba(0xffff_ff14)))
            .on_click(move |_, window, cx| on_pick(index, window, cx))
            .when_some(self.on_hover.clone(), |el, on_hover| {
                el.on_hover(move |hovered, window, cx| on_hover(index, *hovered, window, cx))
            })
    }
}

impl RenderOnce for ChoicePopup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (footer, aside) = (self.footer.take(), self.aside.take());
        let title = div().font_weight(FontWeight::BOLD).child(self.name.clone());
        let rows: Vec<Stateful<Div>> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| self.render_row(index, row, theme))
            .collect();
        let on_close = self.on_close;
        let id = self.id;
        let card = tooltip_frame(theme)
            .id(id)
            .debug_selector(move || id.to_owned())
            .occlude()
            .min_w(px(240.))
            .max_w(px(MAX_WIDTH))
            .max_h(window.viewport_size().height - px(2. * WINDOW_MARGIN))
            .overflow_y_scroll()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(move |_, window, cx| on_close(window, cx))
            .child(header_frame(self.art.header.as_ref(), title, theme))
            .child(
                div()
                    .py(px(5.))
                    .text_center()
                    .italic()
                    .text_color(theme.colors.text_muted)
                    .child("Select One:"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .pb(px(5.))
                    .children(rows),
            )
            .children(footer.map(|footer| div().px(px(8.)).pb(px(6.)).child(footer)));
        let side = side(self.node, window.viewport_size().width);
        let aside = aside.map(|aside| {
            let card = tooltip_frame(theme)
                .max_w(px(MAX_WIDTH))
                .px(px(8.))
                .pb(px(6.))
                .child(aside);
            beside(self.node, side.other(), card).with_priority(LAYER - 1)
        });
        div()
            .absolute()
            .child(beside(self.node, side, card).with_priority(LAYER))
            .children(aside)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, px, size};

    use super::{Side, side};

    #[test]
    fn the_popup_does_not_cover_its_node() {
        let node = |x| Bounds::centered_at(point(px(x), px(300.)), size(px(40.), px(40.)));
        let window = px(1440.);
        assert_eq!(side(node(600.), window), Side::Right);
        assert_eq!(side(node(1200.), window), Side::Left);
        // Neither side of a narrow window has the space.
        assert_eq!(side(node(400.), px(800.)), Side::Right);
    }
}
