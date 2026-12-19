//! The Mod Browser (upstream `ConfigModBrowser.lua`): a searchable list of the modifier lines
//! that the mod parser reads, which adds the chosen line to a custom modifier group.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, Focusable, IntoElement, KeyBinding,
    ParentElement, Render, ScrollStrategy, Styled, Subscription, Task, Window, actions, deferred,
    div, prelude::*, px, relative, rgb,
};
use pob_build::ModBrowserEntry;
use pob_core::Game;
use pob_session::views::config_tab::mod_search::filter;
use rubigo::{Button, List, ListEvent, Modal, TextInput, TextInputEvent, Theme};

use crate::session::SessionController;
use crate::widgets::form::muted;

/// Key context of the Mod Browser.
const CONTEXT: &str = "ModBrowser";
/// The longest search of upstream.
const SEARCH_LIMIT: usize = 100;
/// Height of a modifier row.
const ROW_HEIGHT: f32 = 24.;
/// Height of the list of modifiers.
const LIST_HEIGHT: f32 = 454.;
/// The caveats of upstream, which the `?` button shows.
pub(super) const MOD_BROWSER_HELP: &str = "This menu currently contains supported mod lines \
from tree nodes and item modifiers only.\n\nThis menu is not a representation of what PoB can \
parse, and this is only a limited list of mods. Additionally, some mods might be local to items \
and might not function in custom modifiers.\n\nA mod being supported does not necessarily mean \
that it will be included in calculations, and only means that the mod parser accepts it.";

actions!(
    mod_browser,
    [
        /// Select the modifier above the selected one.
        SelectPreviousModifier,
        /// Select the modifier below the selected one.
        SelectNextModifier,
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPreviousModifier, Some(CONTEXT)),
        KeyBinding::new("down", SelectNextModifier, Some(CONTEXT)),
    ]);
}

/// What the Mod Browser asks of the custom modifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ModBrowserEvent {
    /// Add the line to the group, and close.
    Add(String),
    /// Close without a change.
    Close,
}

enum Entries {
    Loading { _task: Task<()> },
    Ready(Arc<[ModBrowserEntry]>),
    Failed(String),
}

/// The Mod Browser dialog.
pub(super) struct ModBrowser {
    entries: Entries,
    search: Entity<TextInput>,
    /// The entries that match the search, in their order.
    shown: Rc<RefCell<Vec<ModBrowserEntry>>>,
    list: Entity<List>,
    selected: usize,
    /// The row under the pointer, whose sources show.
    hovered: Option<usize>,
    help: bool,
    /// Whether the next frame puts the focus in the search, as the dialog opens.
    focus_search: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ModBrowserEvent> for ModBrowser {}

impl ModBrowser {
    pub(super) fn new(
        session: &Entity<SessionController>,
        game: Game,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextInput::new(window, cx).max_chars(SEARCH_LIMIT));
        let shown: Rc<RefCell<Vec<ModBrowserEntry>>> = Rc::default();
        let rows = Rc::clone(&shown);
        let browser = cx.weak_entity();
        let list = cx.new(|cx| {
            List::new(
                "mod-browser-list",
                0,
                move |index, _, _, _| {
                    let text = rows
                        .borrow()
                        .get(index)
                        .map_or_else(String::new, |entry| entry.text.clone());
                    let browser = browser.clone();
                    div()
                        .id(("mod-browser-row", index))
                        .debug_selector(move || format!("mod-browser-row-{index}"))
                        .w_full()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(13.6))
                        .text_color(rgb(0x78_a8_ff))
                        .on_hover(move |hovered, _, cx| {
                            let _ = browser.update(cx, |browser, cx| {
                                browser.hover(index, *hovered, cx);
                            });
                        })
                        .child(text)
                        .into_any_element()
                },
                cx,
            )
            .row_height(px(ROW_HEIGHT))
            .outline_selected()
            .aria_label("Modifiers")
            .empty_text("No matching modifiers found")
        });
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, event, cx| match event {
                TextInputEvent::Change => this.refilter(cx),
                TextInputEvent::Submit => this.add_selected(cx),
                TextInputEvent::Cancel => {}
            }),
            cx.subscribe(&list, |this, _, event, cx| match *event {
                ListEvent::Select(Some(index)) => {
                    this.selected = index;
                    cx.notify();
                }
                ListEvent::Select(None) => {}
                ListEvent::Activate(index) => {
                    this.selected = index;
                    this.add_selected(cx);
                }
            }),
        ];
        let request = session.read(cx).query(
            move |workbench| workbench.list_mod_browser_entries(game),
            cx,
        );
        let task = cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                this.entries = match result {
                    Ok(entries) => Entries::Ready(entries.into()),
                    Err(error) => Entries::Failed(error.to_string()),
                };
                this.refilter(cx);
            });
        });
        Self {
            entries: Entries::Loading { _task: task },
            search,
            shown,
            list,
            selected: 0,
            hovered: None,
            help: false,
            focus_search: true,
            _subscriptions: subscriptions,
        }
    }

    /// Shows the entries that match the search, and selects the first.
    fn refilter(&mut self, cx: &mut Context<Self>) {
        let shown: Vec<ModBrowserEntry> = match &self.entries {
            Entries::Ready(entries) => {
                let query = self.search.read(cx).text().to_string();
                filter(entries, &query)
                    .into_iter()
                    .filter_map(|index| entries.get(index).cloned())
                    .collect()
            }
            Entries::Loading { .. } | Entries::Failed(_) => Vec::new(),
        };
        let count = shown.len();
        *self.shown.borrow_mut() = shown;
        self.selected = 0;
        self.hovered = None;
        self.list.update(cx, |list, cx| {
            list.set_count(count, cx);
            list.set_selected((count > 0).then_some(0), cx);
            list.scroll_to_item(0, ScrollStrategy::Top);
        });
        cx.notify();
    }

    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.shown.borrow().len();
        if count == 0 {
            return;
        }
        self.selected = if down {
            (self.selected + 1).min(count - 1)
        } else {
            self.selected.saturating_sub(1)
        };
        let selected = self.selected;
        self.list.update(cx, |list, cx| {
            list.set_selected(Some(selected), cx);
            list.scroll_to_item(selected, ScrollStrategy::Nearest);
        });
        cx.notify();
    }

    fn add_selected(&mut self, cx: &mut Context<Self>) {
        let text = self
            .shown
            .borrow()
            .get(self.selected)
            .map(|entry| entry.text.clone());
        if let Some(text) = text {
            cx.emit(ModBrowserEvent::Add(text));
        }
    }

    fn hover(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hovered = Some(index);
        } else if self.hovered == Some(index) {
            self.hovered = None;
        }
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        super::clear_search_field(&self.search, window, cx);
        self.refilter(cx);
    }

    fn render_list(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let notice = match &self.entries {
            Entries::Loading { .. } => Some("Loading modifiers...".to_owned()),
            Entries::Failed(error) => Some(format!("Could not load modifiers: {error}")),
            Entries::Ready(entries) if entries.is_empty() => Some("No modifiers found.".to_owned()),
            Entries::Ready(_) => None,
        };
        if let Some(notice) = notice {
            return muted(notice, cx);
        }
        let sources: Vec<String> = self
            .hovered
            .and_then(|index| {
                self.shown
                    .borrow()
                    .get(index)
                    .map(|entry| entry.sources.clone())
            })
            .unwrap_or_default();
        div()
            .relative()
            .child(
                div()
                    .h(px(LIST_HEIGHT))
                    .border_1()
                    .border_color(crate::widgets::colors::border())
                    .bg(theme.colors.background)
                    .child(self.list.clone()),
            )
            .when(!sources.is_empty(), |wrap| {
                wrap.child(
                    div()
                        .debug_selector(|| "mod-browser-sources".to_owned())
                        .absolute()
                        .right(px(8.))
                        .bottom(px(8.))
                        .px(px(8.))
                        .py(px(4.8))
                        .text_size(px(12.8))
                        .bg(theme.colors.surface)
                        .border_1()
                        .border_color(theme.colors.border_strong)
                        .children(sources),
                )
            })
    }

    fn render_search(&self, cx: &Context<Self>) -> Div {
        let searching = !self.search.read(cx).text().is_empty();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child("Search:")
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .debug_selector(|| "mod-browser-search".to_owned())
                            .flex_1()
                            .child(self.search.clone()),
                    )
                    .when(searching, |field| {
                        field.child(
                            div()
                                .debug_selector(|| "mod-browser-clear".to_owned())
                                .child(Button::new("mod-browser-clear", "X").on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.clear_search(window, cx);
                                    }),
                                )),
                        )
                    }),
            )
    }

    fn render_help(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        div()
            .relative()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("mod-browser-help")
                    .debug_selector(|| "mod-browser-help".to_owned())
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        this.help = *hovered;
                        cx.notify();
                    }))
                    .child(Button::new("mod-browser-help-button", "?")),
            )
            .when(self.help, |help| {
                help.child(
                    deferred(
                        div()
                            .debug_selector(|| "mod-browser-help-tooltip".to_owned())
                            .absolute()
                            .bottom(px(33.))
                            .w(px(512.))
                            .px(px(11.2))
                            .py(px(8.))
                            .text_size(px(13.6))
                            .bg(theme.colors.surface)
                            .border_1()
                            .border_color(theme.colors.border_strong)
                            .children(MOD_BROWSER_HELP.split("\n\n").enumerate().map(
                                |(index, text)| {
                                    div().when(index > 0, |p| p.mt(px(17.7))).child(text)
                                },
                            )),
                    )
                    .with_priority(rubigo::layers::TOOLTIP),
                )
            })
    }
}

impl Render for ModBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.focus_search) {
            // The modal takes the focus as its first frame draws, unless the focus is already
            // inside it. Move the focus after that draw.
            let search = self.search.focus_handle(cx);
            window.defer(cx, move |window, cx| window.focus(&search, cx));
        }
        let theme = Theme::get(cx);
        let can_add = !self.shown.borrow().is_empty();
        let close = cx.entity().downgrade();
        Modal::new("mod-browser", "Mod Browser")
            .close_button(false)
            .w(px(720.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, |_, cx| cx.emit(ModBrowserEvent::Close));
            })
            .child(
                div()
                    .key_context(CONTEXT)
                    .on_action(cx.listener(|this, _: &SelectPreviousModifier, _, cx| {
                        this.step(false, cx);
                    }))
                    .on_action(cx.listener(|this, _: &SelectNextModifier, _, cx| {
                        this.step(true, cx);
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .line_height(relative(theme.text.line_height))
                    .child(self.render_list(cx))
                    .child(self.render_search(cx))
                    .child(
                        div()
                            .flex()
                            .justify_center()
                            .gap(px(8.))
                            .child(
                                div().debug_selector(|| "mod-browser-add".to_owned()).child(
                                    Button::new("mod-browser-add", "Add")
                                        .disabled(!can_add)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.add_selected(cx)),
                                        ),
                                ),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "mod-browser-cancel".to_owned())
                                    .child(Button::new("mod-browser-cancel", "Cancel").on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(ModBrowserEvent::Close)),
                                    )),
                            ),
                    )
                    .child(self.render_help(cx)),
            )
    }
}
