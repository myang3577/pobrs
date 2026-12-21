//! The quick switcher (Mod+K): one search over the commands where the focus was, the game switch,
//! the tabs of the build, the other windows, the saved builds, and the loadouts, socket groups,
//! items, passives, stats, and configuration options of the build. Enter runs the selected row,
//! Mod+Enter opens a saved build in a new window, and Escape closes the switcher.
//!
//! The rows come from the code that already describes them, so they stay up to date: the
//! commands from the action registry (doc comment and key binding), the tabs from
//! [`crate::tabs::TabId`], the windows from the window list, the builds from the saved build list,
//! and the rest from the views of the build and its tabs.

mod commands;
mod list;
mod objects;
mod places;
mod rows;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding,
    KeyContext, Render, SharedString, Subscription, Window, actions, deferred, div, prelude::*, px,
    relative,
};
use list::ShownEntry;
use rubigo::{FocusNext, FocusPrevious, List, ListEvent, TextInput, TextInputEvent, Theme, layers};

pub use commands::{ActionListing, HIDDEN_ACTIONS, action_listing, game_row};
pub use objects::{BuildObjects, CalcStat, ConfigOptionEntry, NamedNode, StatEntry, object_rows};
pub use places::{build_rows, window_rows};
pub use rows::{RecentRows, SwitcherGroup, SwitcherRow, SwitcherTarget};

actions!(
    quick_switcher,
    [
        /// Select the row above the selected one.
        SelectPrevious,
        /// Select the row below the selected one.
        SelectNext,
        /// Close the switcher without a change.
        Close,
        /// Run the selected row; a saved build opens in a new window.
        RunInNewWindow,
    ]
);

/// Key context of the switcher. It is also a modal, so the shortcuts of the views wait.
const CONTEXT: &str = "QuickSwitcher";

const WIDTH: f32 = 560.;
const LIST_HEIGHT: f32 = 360.;
const TOP_OFFSET: f32 = 80.;

/// Binds the keys of the switcher.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, Some(CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(CONTEXT)),
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            RunInNewWindow,
            Some(CONTEXT),
        ),
    ]);
}

/// What the switcher asks of the shell.
#[derive(Debug, Clone)]
pub enum SwitcherEvent {
    /// Close the switcher and run the target; a saved build opens in a new window when
    /// `new_window` is set.
    Run {
        /// What the row does.
        target: SwitcherTarget,
        /// Whether Mod+Enter ran the row.
        new_window: bool,
    },
    /// Close the switcher without a change.
    Close,
}

/// The quick switcher.
pub struct QuickSwitcher {
    rows: Vec<SwitcherRow>,
    /// The rows that match the search under their group headers, the best first.
    shown: Rc<RefCell<Vec<ShownEntry>>>,
    search: Entity<TextInput>,
    /// The list of the shown rows, which holds the selection.
    list: Entity<List>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SwitcherEvent> for QuickSwitcher {}

impl QuickSwitcher {
    /// The switcher with the commands at the focus of `window` and the rows `places`. The command
    /// rows of `places` go with the other commands, by title. Call it before the switcher takes
    /// the focus.
    pub fn new(places: Vec<SwitcherRow>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut rows = commands::command_rows(window, cx);
        let (commands, places): (Vec<_>, Vec<_>) = places
            .into_iter()
            .partition(|row| row.group == SwitcherGroup::Command);
        rows.extend(commands);
        rows.sort_by(|a, b| a.title.cmp(&b.title));
        rows.extend(places);
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Run a command, or go to a tab, a build, or a part of the build")
        });
        let shown: Rc<RefCell<Vec<ShownEntry>>> = Rc::default();
        let list = list::new_list(&shown, cx);
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, event, cx| match event {
                TextInputEvent::Change => this.refilter(cx),
                TextInputEvent::Submit => {
                    let selected = this.list.read(cx).selected_index();
                    this.run(selected, false, cx);
                }
                TextInputEvent::Cancel => cx.emit(SwitcherEvent::Close),
            }),
            cx.subscribe(&list, |this, _, event, cx| {
                if let ListEvent::Activate(index) = *event {
                    this.run(Some(index), false, cx);
                }
            }),
        ];
        let mut switcher = Self {
            rows,
            shown,
            search,
            list,
            focus_handle: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        switcher.refilter(cx);
        switcher
    }

    /// The search field, which holds the focus while the switcher is open.
    #[must_use]
    pub fn search_focus(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }

    /// The rows that match the search, in the order of the list.
    fn shown_rows(&self) -> Vec<SwitcherRow> {
        self.shown
            .borrow()
            .iter()
            .filter_map(|entry| match entry {
                ShownEntry::Row(row) => Some(row.clone()),
                ShownEntry::Header(_) => None,
            })
            .collect()
    }

    /// The titles of the rows that match the search, in the order of the list.
    #[must_use]
    pub fn shown_titles(&self) -> Vec<SharedString> {
        self.shown_rows().into_iter().map(|row| row.title).collect()
    }

    /// The groups of the headers of the list, in order.
    #[must_use]
    pub fn shown_groups(&self) -> Vec<SwitcherGroup> {
        self.shown
            .borrow()
            .iter()
            .filter_map(|entry| match entry {
                ShownEntry::Header(group) => Some(*group),
                ShownEntry::Row(_) => None,
            })
            .collect()
    }

    /// The shown row with the title `title`.
    #[must_use]
    pub fn shown_row(&self, title: &str) -> Option<SwitcherRow> {
        self.shown_rows().into_iter().find(|row| row.title == title)
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let text = self.search.read(cx).text().to_string();
        let order = rows::ranked(&self.rows, &text, &RecentRows::keys(cx));
        let shown = list::grouped(&self.rows, &order);
        let count = shown.len();
        *self.shown.borrow_mut() = shown;
        self.list.update(cx, |list, cx| list.reset(count, cx));
        cx.notify();
    }

    /// Runs the shown row `index`.
    fn run(&mut self, index: Option<usize>, new_window: bool, cx: &mut Context<Self>) {
        let entry = index.and_then(|index| self.shown.borrow().get(index).cloned());
        if let Some(ShownEntry::Row(row)) = entry {
            RecentRows::record(row.key, cx);
            cx.emit(SwitcherEvent::Run {
                target: row.target,
                new_window,
            });
        }
    }
}

impl Focusable for QuickSwitcher {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for QuickSwitcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let search = self.search.focus_handle(cx);
        let search_after_click = search.clone();
        let mut key_context = KeyContext::default();
        key_context.add("Modal");
        key_context.add(CONTEXT);
        let panel = div()
            .id("quick-switcher")
            .debug_selector(|| "quick-switcher".to_owned())
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.list.update(cx, |list, cx| list.select_by(-1, cx));
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.list.update(cx, |list, cx| list.select_by(1, cx));
            }))
            .on_action(cx.listener(|_, _: &Close, _, cx| cx.emit(SwitcherEvent::Close)))
            .on_action(cx.listener(|this, _: &RunInNewWindow, _, cx| {
                let selected = this.list.read(cx).selected_index();
                this.run(selected, true, cx);
            }))
            // The search keeps the focus: Tab would move it to the controls behind the backdrop,
            // and a click on a row would leave it in the list, where typing does not search.
            .capture_action(move |_: &FocusNext, window, cx| {
                window.focus(&search, cx);
                cx.stop_propagation();
            })
            .capture_action({
                let search = self.search.focus_handle(cx);
                move |_: &FocusPrevious, window, cx| {
                    window.focus(&search, cx);
                    cx.stop_propagation();
                }
            })
            .on_mouse_up(gpui::MouseButton::Left, move |_, window, cx| {
                window.focus(&search_after_click, cx);
            })
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(theme.space.md)
            .w(px(WIDTH))
            .max_w(relative(0.92))
            .p(theme.space.md)
            .bg(theme.colors.surface)
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .rounded(theme.border.radius)
            .child(self.search.clone())
            .child(div().h(px(LIST_HEIGHT)).child(self.list.clone()));
        let backdrop = div()
            .id("quick-switcher-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(TOP_OFFSET))
            .bg(theme.colors.backdrop)
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(SwitcherEvent::Close)),
            )
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(panel);
        deferred(backdrop).with_priority(layers::MODAL)
    }
}
