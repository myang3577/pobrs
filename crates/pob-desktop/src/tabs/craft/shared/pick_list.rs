//! A searchable list with art and group headings, and the dialog that lets the user pick one row
//! of it: a base, or an item of the build.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, Styled, Subscription,
    WeakEntity, Window, div, prelude::*, px,
};
use rubigo::{IconName, List, ListEvent, Modal, TextInput, TextInputEvent, Theme};

use super::art::ItemArt;
use crate::tabs::craft::state::CraftState;

/// Height of a row with two lines.
const ROW_HEIGHT: f32 = 44.;
/// Side of the art of a row.
const ART_SIDE: f32 = 34.;
/// Height of the list.
const LIST_HEIGHT: f32 = 460.;
/// Width of the dialog.
const DIALOG_WIDTH: f32 = 560.;

/// A row to pick.
#[derive(Debug, Clone)]
pub(in crate::tabs::craft) struct PickRow {
    /// What [`PickEvent`] tells about the row.
    pub(in crate::tabs::craft) key: usize,
    /// The heading that the row is below. The rows of a group follow each other.
    pub(in crate::tabs::craft) group: SharedString,
    /// `BaseItemTypes.Id` of the art. `None` leaves no space for art.
    pub(in crate::tabs::craft) art: Option<String>,
    /// The first line.
    pub(in crate::tabs::craft) title: SharedString,
    /// The color of the first line.
    pub(in crate::tabs::craft) color: Option<Hsla>,
    /// The second line.
    pub(in crate::tabs::craft) detail: SharedString,
}

impl PickRow {
    fn matches(&self, words: &[String]) -> bool {
        let text = format!("{} {} {}", self.title, self.detail, self.group).to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

/// What the user did in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tabs::craft) enum PickEvent {
    /// The row with this key is selected, by a click or a key.
    Selected(usize),
    /// The user clicked the row with this key, or pressed Enter on it.
    Picked(usize),
}

enum Line {
    Heading(SharedString),
    Row(PickRow),
}

/// The searchable list.
pub(in crate::tabs::craft) struct PickList {
    rows: Vec<PickRow>,
    /// The headings and the rows that match the search.
    lines: Rc<RefCell<Vec<Line>>>,
    search: Entity<TextInput>,
    list: Entity<List>,
    selected: Option<usize>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<PickEvent> for PickList {}

impl Focusable for PickList {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl PickList {
    /// A list of `rows`, whose art `art` draws. `id` names its elements: `<id>-list` and
    /// `<id>-row-<key>`.
    pub(in crate::tabs::craft) fn new(
        id: &'static str,
        art: ItemArt,
        rows: Vec<PickRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextInput::search(window, cx));
        let lines: Rc<RefCell<Vec<Line>>> = Rc::default();
        let drawn = Rc::clone(&lines);
        let picks = cx.weak_entity();
        let headings = Rc::clone(&lines);
        let list = cx.new(|cx| {
            List::new(
                format!("{id}-list"),
                0,
                move |index, _, window, cx| match drawn.borrow().get(index) {
                    Some(Line::Heading(text)) => heading(text.clone(), cx),
                    Some(Line::Row(row)) => render_row(id, row, &picks, &art, window, cx),
                    None => div().into_any_element(),
                },
                cx,
            )
            .row_height(px(ROW_HEIGHT))
            .header_rows(move |index, _| {
                matches!(headings.borrow().get(index), Some(Line::Heading(_)))
            })
            .empty_text("Nothing matches the search.")
        });
        let subscriptions = [
            cx.subscribe(&search, |this, _, event, cx| match event {
                TextInputEvent::Change => this.refilter(cx),
                TextInputEvent::Submit => {
                    if let Some(key) = this.selected {
                        cx.emit(PickEvent::Picked(key));
                    }
                }
                TextInputEvent::Cancel => {}
            }),
            cx.subscribe(&list, |this, _, event, cx| match *event {
                ListEvent::Select(index) => this.select(index, cx),
                ListEvent::Activate(index) => {
                    if let Some(key) = this.key_at(index) {
                        cx.emit(PickEvent::Picked(key));
                    }
                }
            }),
        ];
        let mut picks = Self {
            rows,
            lines,
            search,
            list,
            selected: None,
            _subscriptions: subscriptions,
        };
        picks.refilter(cx);
        picks
    }

    /// Shows `rows` in place of the old ones.
    pub(in crate::tabs::craft) fn set_rows(&mut self, rows: Vec<PickRow>, cx: &mut Context<Self>) {
        self.rows = rows;
        self.refilter(cx);
    }

    fn key_at(&self, index: usize) -> Option<usize> {
        match self.lines.borrow().get(index)? {
            Line::Heading(_) => None,
            Line::Row(row) => Some(row.key),
        }
    }

    fn select(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.selected = index.and_then(|index| self.key_at(index));
        if let Some(key) = self.selected {
            cx.emit(PickEvent::Selected(key));
        }
        cx.notify();
    }

    /// Shows the rows that match the search, and selects the first.
    fn refilter(&mut self, cx: &mut Context<Self>) {
        let search = self.search.read(cx).text().to_lowercase();
        let words: Vec<String> = search.split_whitespace().map(str::to_owned).collect();
        let mut lines = Vec::new();
        let mut group = None;
        for row in self.rows.iter().filter(|row| row.matches(&words)) {
            if group != Some(&row.group) {
                group = Some(&row.group);
                lines.push(Line::Heading(row.group.clone()));
            }
            lines.push(Line::Row(row.clone()));
        }
        let count = lines.len();
        *self.lines.borrow_mut() = lines;
        let first = (count > 1).then_some(1);
        self.list.update(cx, |list, cx| {
            list.reset(count, cx);
            list.set_selected(first, cx);
        });
        self.select(first, cx);
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = match event.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            _ => return,
        };
        self.list.update(cx, |list, cx| list.select_by(delta, cx));
        cx.stop_propagation();
    }
}

fn heading(text: SharedString, cx: &App) -> AnyElement {
    let theme = Theme::get(cx);
    div()
        .size_full()
        .flex()
        .items_end()
        .pb(px(6.))
        .text_size(theme.text.small)
        .font_weight(theme.text.section_weight)
        .text_color(theme.colors.text_muted)
        .child(text)
        .into_any_element()
}

fn render_row(
    id: &'static str,
    row: &PickRow,
    picks: &WeakEntity<PickList>,
    art: &ItemArt,
    window: &Window,
    cx: &mut App,
) -> AnyElement {
    let art = row
        .art
        .as_deref()
        .map(|base_id| art.draw(Some(base_id), ART_SIDE, IconName::Shirt, window, cx));
    let theme = Theme::get(cx);
    let key = row.key;
    let picks = picks.clone();
    div()
        .id((SharedString::from(format!("{id}-row")), key))
        .debug_selector(move || format!("{id}-row-{key}"))
        .size_full()
        .flex()
        .items_center()
        .gap(px(10.))
        .children(art)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .when_some(row.color, Styled::text_color)
                        .child(row.title.clone()),
                )
                .when(!row.detail.is_empty(), |text| {
                    text.child(
                        div()
                            .truncate()
                            .text_size(theme.text.small)
                            .text_color(theme.colors.text_muted)
                            .child(row.detail.clone()),
                    )
                }),
        )
        .on_click(move |_, _, cx| {
            let _ = picks.update(cx, |_, cx| cx.emit(PickEvent::Picked(key)));
        })
        .into_any_element()
}

impl Render for PickList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .on_key_down(cx.listener(Self::on_key))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.search.clone())
            .child(
                div()
                    .h(px(LIST_HEIGHT))
                    .rounded(theme.border.radius)
                    .border(theme.border.width)
                    .border_color(theme.colors.hairline)
                    .bg(theme.colors.background)
                    .overflow_hidden()
                    .child(self.list.clone()),
            )
    }
}

type OnPick = fn(&mut CraftState, usize, &mut Context<CraftState>);

/// A dialog that closes when the user picks a row.
pub(in crate::tabs::craft) struct PickDialog {
    title: &'static str,
    picks: Entity<PickList>,
    state: WeakEntity<CraftState>,
    _pick: Subscription,
}

impl PickDialog {
    /// Asks for a row of `picks`. `on_pick` gets its key.
    pub(in crate::tabs::craft) fn new(
        title: &'static str,
        picks: Entity<PickList>,
        state: WeakEntity<CraftState>,
        on_pick: OnPick,
        cx: &mut Context<Self>,
    ) -> Self {
        let pick = cx.subscribe(&picks, move |dialog, _, event, cx| {
            if let PickEvent::Picked(key) = *event {
                let _ = dialog.state.update(cx, |state, cx| {
                    state.close_dialog(cx);
                    on_pick(state, key, cx);
                });
            }
        });
        Self {
            title,
            picks,
            state,
            _pick: pick,
        }
    }
}

/// Closes the dialog of `state`, for [`Modal::on_close`].
pub(in crate::tabs::craft) fn closes(
    state: &WeakEntity<CraftState>,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let state = state.clone();
    move |_, cx| {
        let _ = state.update(cx, CraftState::close_dialog);
    }
}

impl Render for PickDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-pick", self.title)
            .w(px(DIALOG_WIDTH))
            .initial_focus(self.picks.focus_handle(cx))
            .on_close(closes(&self.state))
            .child(self.picks.clone())
    }
}
