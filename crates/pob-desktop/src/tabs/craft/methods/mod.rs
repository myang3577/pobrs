//! The list of crafting methods for the item, in groups, with a search. The user picks a method
//! with a click. Fossils join in one resonator first, and the chosen omens join each `PoE` 2 method
//! that they can change.

mod catalog;
mod fossils;
mod omens;
mod tile;

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, ParentElement, Render, Styled, Subscription, Task, UniformListScrollHandle,
    Window, div, prelude::*, px, uniform_list,
};
use pob_core::Game;
use pob_craft::item::CraftItem;
use pob_craft::method::{Method, MethodGroup};
use pob_craft::poe1;
use pob_session::crafting::EstimateReason;
use rubigo::{Button, Scrollbar, TextInput, TextInputEvent};

use self::catalog::{Catalog, Entry};
use super::shared::width::MeasuredWidth;
use super::state::{CraftState, ShowMethod};
use crate::widgets::form::muted;
use crate::widgets::form::view_switch::view_switch;

/// The least width of a tile.
const TILE_MIN_WIDTH: f32 = 250.;
/// Space at the sides of a tile. An empty place has it too, so that all places are equally wide.
const TILE_PADDING: f32 = 8.;
/// Height of a row of tiles with the gap below it.
const ROW_HEIGHT: f32 = 56.;
/// Width of the list for the first frame.
const FIRST_WIDTH: f32 = 600.;

/// What the user can do with the item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Craft {
    /// Use a method.
    Method(Method),
    /// Use a Divine Orb, which gives new values.
    NewValues,
}

/// The user picked this method, with the chosen fossils and omens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct UseMethod(pub(super) Craft);

/// A line of the list.
enum Line {
    /// The heading of a group in the results of a search.
    Heading(MethodGroup),
    /// The positions of the entries of a row of tiles.
    Tiles(Vec<usize>),
}

/// The view of the list.
pub(super) struct MethodList {
    state: Entity<CraftState>,
    catalog: Rc<Catalog>,
    /// The item that [`Self::catalog`] is for, with its game.
    listed: Option<(Game, CraftItem)>,
    group: MethodGroup,
    search: Entity<TextInput>,
    /// `BaseItemTypes.Id` of the chosen fossils.
    fossils: Vec<String>,
    /// `BaseItemTypes.Id` of the chosen omens.
    omens: Vec<String>,
    /// Whether the list is for a step of a plan ([`Catalog::for_plan`]).
    for_plan: bool,
    task: Option<Task<()>>,
    width: MeasuredWidth,
    scroll: UniformListScrollHandle,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<UseMethod> for MethodList {}

impl Focusable for MethodList {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

/// The label of `group` in `game`.
const fn group_label(group: MethodGroup, game: Game) -> &'static str {
    match group {
        MethodGroup::Currency => "Currency",
        MethodGroup::Essence => "Essences",
        MethodGroup::Fossil => "Fossils",
        MethodGroup::Harvest => "Harvest",
        MethodGroup::Bench => "Bench",
        MethodGroup::Influence => "Influence",
        MethodGroup::Eldritch => "Eldritch",
        MethodGroup::Hidden => match game {
            Game::Poe1 => "Veiled",
            Game::Poe2 => "Bones",
        },
        MethodGroup::Emotion => "Emotions",
        MethodGroup::Corruption => "Corruption",
    }
}

impl MethodList {
    pub(super) fn new(
        state: Entity<CraftState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder("Search the methods")
                .aria_label("Search the methods")
        });
        let subscriptions = [
            cx.observe(&state, |list, _, cx| list.follow_item(cx)),
            cx.subscribe(&state, |list, _, event: &ShowMethod, cx| {
                list.show_method(&event.0, cx);
            }),
            cx.subscribe(&search, |list, search, event, cx| {
                if *event == TextInputEvent::Cancel {
                    search.update(cx, |search, cx| search.set_text("", cx));
                }
                list.show_top(cx);
            }),
        ];
        let mut list = Self {
            state,
            catalog: Rc::default(),
            listed: None,
            group: MethodGroup::Currency,
            search,
            fossils: Vec::new(),
            omens: Vec::new(),
            for_plan: false,
            task: None,
            width: MeasuredWidth::default(),
            scroll: UniformListScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        list.follow_item(cx);
        list
    }

    /// The list for a step of a plan, which offers also the methods that the item cannot take now.
    pub(super) fn for_plan(
        state: Entity<CraftState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut list = Self::new(state, window, cx);
        list.for_plan = true;
        list.reload(cx);
        list
    }

    /// Why the results of the methods that the item can take now are estimates.
    pub(super) fn reasons(&self) -> &[EstimateReason] {
        &self.catalog.reasons
    }

    /// Takes the omens of `method` out of the choice, after one use spent them.
    pub(super) fn spend_omens(&mut self, method: &Method, cx: &mut Context<Self>) {
        if let Method::Poe2(method) = method {
            self.omens.retain(|omen| !method.omens().contains(omen));
            self.reload(cx);
        }
    }

    /// Lists the methods again when the item is a different one. Its values do not count.
    fn follow_item(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let listed = state
            .bench()
            .map(|bench| (state.game(), bench.item().clone()));
        if listed == self.listed {
            return;
        }
        let same_game = self.listed.as_ref().map(|(game, _)| *game) == Some(state.game());
        if !same_game {
            self.fossils.clear();
            self.omens.clear();
            self.group = MethodGroup::Currency;
            self.catalog = Rc::default();
        }
        self.listed = listed;
        self.reload(cx);
    }

    /// Reads the methods in the background. The old ones show until then.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(bench) = state.bench().cloned() else {
            return;
        };
        let (fossils, omens) = (self.fossils.clone(), self.omens.clone());
        let for_plan = self.for_plan;
        let request = state.session().read(cx).query(
            move |_| {
                let catalog = Catalog::read(&bench, &fossils, &omens);
                Ok(if for_plan {
                    catalog.for_plan()
                } else {
                    catalog
                })
            },
            cx,
        );
        self.task = Some(cx.spawn(async move |list, cx| {
            let catalog = request.await.unwrap_or_default();
            let _ = list.update(cx, |list, cx| {
                list.catalog = Rc::new(catalog);
                let groups = list.catalog.groups();
                if !groups.contains(&list.group) {
                    list.group = groups.first().copied().unwrap_or(MethodGroup::Currency);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn show_group(&mut self, group: MethodGroup, cx: &mut Context<Self>) {
        self.group = group;
        self.search.update(cx, |search, cx| search.set_text("", cx));
        self.show_top(cx);
    }

    /// Shows only `method`, and chooses its omens. Fossils wait for their use.
    fn show_method(&mut self, method: &Method, cx: &mut Context<Self>) {
        let workbench = self.state.read(cx).workbench();
        let Some(game) = workbench.map(|workbench| Arc::clone(&workbench.game)) else {
            return;
        };
        let search = match method {
            Method::Poe1(poe1::Method::Fossils { fossils, .. }) => {
                self.group = MethodGroup::Fossil;
                self.fossils.clone_from(fossils);
                String::new()
            }
            Method::Poe1(_) => game.method_name(method).unwrap_or_default(),
            Method::Poe2(method) => {
                self.omens = method.omens().to_vec();
                game.item_name(method.base_id()).to_owned()
            }
        };
        self.search
            .update(cx, |input, cx| input.set_text(search, cx));
        self.reload(cx);
        self.show_top(cx);
    }

    fn show_top(&self, cx: &mut Context<Self>) {
        self.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
        cx.notify();
    }

    /// Uses the entry, or adds a fossil to the choice.
    fn pick(&mut self, entry: &Entry, cx: &mut Context<Self>) {
        if let Some(fossil) = entry.fossil() {
            self.toggle_fossil(fossil.to_owned(), cx);
        } else if entry.blocked.is_none() {
            cx.emit(UseMethod(entry.craft.clone()));
        }
    }

    /// The rows of tiles: the open group, or each group with a match while there is a search.
    fn lines(&self, columns: usize, cx: &App) -> Vec<Line> {
        let search = self.search.read(cx).text().trim().to_lowercase();
        let words: Vec<&str> = search.split_whitespace().collect();
        let mut lines = Vec::new();
        for group in self.catalog.groups() {
            if words.is_empty() && group != self.group {
                continue;
            }
            let shown: Vec<usize> = self.catalog.matches(group, &words).collect();
            if !words.is_empty() && !shown.is_empty() {
                lines.push(Line::Heading(group));
            }
            lines.extend(shown.chunks(columns).map(|row| Line::Tiles(row.to_vec())));
        }
        lines
    }

    fn render_groups(&self, cx: &Context<Self>) -> Div {
        let game = self.state.read(cx).game();
        let searching = !self.search.read(cx).text().trim().is_empty();
        let buttons = self.catalog.groups().into_iter().map(|group| {
            let label = group_label(group, game);
            let id = format!("craft-group-{}", label.to_lowercase());
            let button = Button::new(id, label)
                .on_click(cx.listener(move |list, _, _, cx| list.show_group(group, cx)));
            (button, !searching && group == self.group)
        });
        view_switch(buttons.collect::<Vec<_>>(), cx)
    }

    fn render_tiles(&self, cx: &Context<Self>) -> AnyElement {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "The page is some thousand pixels wide."
        )]
        let columns = ((self.width.get(FIRST_WIDTH) / TILE_MIN_WIDTH) as usize).max(1);
        let lines = Rc::new(self.lines(columns, cx));
        if lines.is_empty() {
            let text = if self.catalog.entries.is_empty() {
                "Loading the methods…"
            } else {
                "No method matches the search."
            };
            return muted(text, cx).into_any_element();
        }
        let list = cx.entity().downgrade();
        let count = lines.len();
        uniform_list("craft-methods", count, move |range, window, cx| {
            let drawn = list.update(cx, |list, cx| {
                let line = |at| list.render_line(&lines[at], columns, window, cx);
                range.map(line).collect::<Vec<_>>()
            });
            drawn.unwrap_or_default()
        })
        .track_scroll(&self.scroll)
        .size_full()
        .into_any_element()
    }

    fn render_line(
        &self,
        line: &Line,
        columns: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = div().h(px(ROW_HEIGHT)).w_full().flex().gap(px(8.));
        match line {
            Line::Heading(group) => {
                let label = group_label(*group, self.state.read(cx).game());
                row.items_end()
                    .pb(px(8.))
                    .child(muted(label, cx))
                    .into_any_element()
            }
            Line::Tiles(entries) => {
                let catalog = Rc::clone(&self.catalog);
                let tiles: Vec<AnyElement> = entries
                    .iter()
                    .filter_map(|&at| Some((at, catalog.entries.get(at)?)))
                    .map(|(at, entry)| self.render_tile(at, entry, window, cx))
                    .collect();
                let empty = columns.saturating_sub(tiles.len());
                row.pb(px(8.))
                    .children(tiles)
                    .children((0..empty).map(|_| div().flex_1().px(px(TILE_PADDING))))
                    .into_any_element()
            }
        }
    }
}

impl Render for MethodList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fossils = self.render_fossils(window, cx);
        let omens = self.render_omens(window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .debug_selector(|| "craft-method-search".to_owned())
                    .flex_none()
                    .child(self.search.clone()),
            )
            .child(self.render_groups(cx).flex_none())
            .children(omens)
            .children(fossils)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.width.probe(cx))
                    .child(self.render_tiles(cx))
                    .child(
                        Scrollbar::vertical("craft-methods-y", &self.scroll)
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }
}
