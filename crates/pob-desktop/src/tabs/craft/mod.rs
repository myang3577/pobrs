//! The Crafting page: the item header with the item that the user crafts, and the parts that work
//! on it. A wide page has the header at the left of the part, and a narrow one has it above.
//!
//! [`state::CraftState`] has what the parts share, [`shared`] has their common controls, and
//! [`parts`] lists them.

mod actions;
mod calculator;
mod header;
mod methods;
mod modifiers;
mod parts;
mod prices;
mod shared;
mod simulator;
mod state;
mod steps;

use gpui::{
    AnyElement, AnyView, Context, Entity, Hsla, IntoElement, ParentElement, Render, ScrollHandle,
    Styled, Subscription, Window, div, prelude::*, px,
};
use pob_session::crafting::bench::CraftingBench;
use rubigo::{Button, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

pub use self::actions::{
    AddCraftModifier, AddToBuild, Calculate, CancelCalculation, ChooseBase, OpenPrices,
    ReplaceInBuild, RestartCraft, TakeFromBuild,
};
use self::header::ItemHeader;
use self::parts::{PARTS, STEP_BY_STEP};
use self::shared::width::MeasuredWidth;
pub use self::simulator::{
    AddCraftPlanStep, NewCraftPlan, RunCraftPlan, SaveCraftPlan, StopCraftPlan,
};
use self::state::{CraftState, ShowMethod, Status};
use crate::header::game_metadata::game_label;
use crate::header::{CraftingSubject, DocumentCommands};
use crate::rail::{Page, ToolId};
use crate::session::SessionController;
use crate::widgets::form::view_switch::view_switch;

/// Padding of the page.
const PADDING: f32 = 16.;
/// Gap between the panels.
const GAP: f32 = 14.;
/// Page width from which the header is at the left of the part.
const COLUMNS_FROM: f32 = 960.;
/// Width of the header beside the part.
const HEADER_WIDTH: f32 = 340.;
/// The least height of a part below the header. A lower page scrolls.
const PART_MIN_HEIGHT: f32 = 420.;
/// Page width for the first frame.
const FIRST_WIDTH: f32 = 860.;

/// The color of the Crafting page.
fn craft_hue() -> Hsla {
    Page::Crafting.hue()
}

/// The Crafting page of a window.
pub struct CraftTab {
    state: Entity<CraftState>,
    header: Entity<ItemHeader>,
    /// The view of each part that the user opened, in the order of [`PARTS`].
    views: Vec<Option<AnyView>>,
    shown: usize,
    width: MeasuredWidth,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl CraftTab {
    /// The page for the build of `session`. It loads nothing until the user opens it.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|cx| CraftState::new(session, cx));
        let header = cx.new(|cx| ItemHeader::new(state.clone(), window, cx));
        let subscriptions = [
            cx.observe_in(&state, window, |_, state, window, cx| {
                if state.update(cx, |state, _| state.take_wants_base()) {
                    header::open_base_picker(&state, window, cx);
                }
                cx.notify();
            }),
            cx.subscribe(&state, |tab, _, _: &ShowMethod, cx| {
                tab.show_part(STEP_BY_STEP, cx);
            }),
        ];
        Self {
            state,
            header,
            views: PARTS.iter().map(|_| None).collect(),
            shown: 0,
            width: MeasuredWidth::default(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Loads the crafting data of the game when the page opens.
    pub(crate) fn open(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, CraftState::open);
    }

    /// Drops the request for the base picker, so that it does not open over another page.
    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        self.state
            .update(cx, |state, _| state.set_wants_base(false));
    }

    /// Puts a copy of the item `id` of the build on the page.
    pub(crate) fn take_build_item(&mut self, id: u32, cx: &mut Context<Self>) {
        self.state
            .update(cx, |state, cx| state.take_build_item(id, cx));
    }

    /// Whether a dialog of the page is open.
    #[must_use]
    pub fn has_open_modal(&self, cx: &gpui::App) -> bool {
        self.state.read(cx).dialog().is_some()
    }

    /// The open dialog, for the modal layer of the shell.
    pub(crate) fn render_dialog(&self, cx: &gpui::App) -> Option<AnyElement> {
        let dialog = self.state.read(cx).dialog()?;
        Some(dialog.clone().into_any_element())
    }

    /// The item on the page.
    #[must_use]
    pub fn bench<'a>(&self, cx: &'a gpui::App) -> Option<&'a CraftingBench> {
        self.state.read(cx).bench()
    }

    /// The item for the header and the title of the window.
    pub(crate) fn subject(&self, cx: &gpui::App) -> CraftingSubject {
        let state = self.state.read(cx);
        let game = game_label(state.game());
        let Some(bench) = state.bench() else {
            return CraftingSubject {
                name: ToolId::Crafting.label().to_owned(),
                detail: format!("{game}, no item"),
                commands: DocumentCommands::default(),
            };
        };
        let item = bench.item();
        CraftingSubject {
            name: bench.game().base_name(item).to_owned(),
            detail: format!("{game} crafting, item level {}", item.item_level),
            commands: DocumentCommands {
                can_undo: bench.can_undo(),
                can_redo: bench.can_redo(),
                can_save: false,
            },
        }
    }

    fn move_history(&mut self, change: fn(&mut CraftingBench), cx: &mut Context<Self>) {
        self.state
            .update(cx, |state, cx| state.move_history(change, cx));
    }

    fn scrollbar(&self, id: &'static str) -> Scrollbar {
        Scrollbar::vertical(id, &self.scroll).overlay().auto_hide()
    }

    fn show_part(&mut self, at: usize, cx: &mut Context<Self>) {
        self.shown = at;
        cx.notify();
    }

    /// The part switch and the open part.
    fn render_part(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let part = &PARTS[self.shown];
        let state = &self.state;
        let view = self.views[self.shown]
            .get_or_insert_with(|| (part.view)(state.clone(), window, cx))
            .clone();
        let switch = (PARTS.len() > 1).then(|| {
            let buttons = PARTS.iter().enumerate().map(|(at, part)| {
                let button = Button::new(format!("craft-part-{}", part.id), part.label)
                    .icon(part.icon)
                    .on_click(cx.listener(move |tab, _, _, cx| tab.show_part(at, cx)));
                (button, at == self.shown)
            });
            view_switch(buttons.collect::<Vec<_>>(), cx).flex_none()
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(switch)
            .child(div().flex_1().min_h_0().child(view))
            .into_any_element()
    }

    /// What the page shows before there is an item.
    fn render_notice(&self, status: &Status, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let (text, error) = match status {
            Status::Loading => ("Loading the crafting data…", None),
            Status::Failed(error) => ("The crafting data did not load.", Some(error.clone())),
            Status::NoItem | Status::Item => (
                "Choose a base, or take an item from the build. Then use crafting methods on it.",
                self.state.read(cx).error().cloned(),
            ),
        };
        let buttons = matches!(status, Status::NoItem).then(|| {
            div()
                .flex()
                .gap(px(8.))
                .child(
                    Button::new("craft-start-base", "Choose a base")
                        .icon(IconName::Shirt)
                        .primary()
                        .on_click(cx.listener(|tab, _, window, cx| {
                            tab.choose_base(&ChooseBase, window, cx);
                        })),
                )
                .child(
                    Button::new("craft-start-build", "Take from build")
                        .icon(IconName::Import)
                        .on_click(cx.listener(|tab, _, window, cx| {
                            tab.take_from_build(&TakeFromBuild, window, cx);
                        })),
                )
        });
        Panel::new("Craft an item")
            .icon(IconName::Hammer, craft_hue())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(div().text_color(theme.colors.text_muted).child(text))
                    .children(error.map(|error| header::warning("craft-error", error, cx)))
                    .children(buttons),
            )
            .into_any_element()
    }

    /// The header beside the part. The header scrolls alone.
    fn render_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .h_full()
                    .w(px(PADDING + HEADER_WIDTH + GAP))
                    .child(
                        div()
                            .scroll_area("craft-header", ScrollAxes::Vertical, &self.scroll)
                            .size_full()
                            .py(px(PADDING))
                            .pl(px(PADDING))
                            .pr(px(GAP))
                            .child(self.header.clone()),
                    )
                    .child(self.scrollbar("craft-header-y")),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .py(px(PADDING))
                    .pr(px(PADDING))
                    .child(self.render_part(window, cx)),
            )
            .into_any_element()
    }

    /// The header above the part. The page scrolls when both do not fit.
    fn render_stack(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let part = self.render_part(window, cx);
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .scroll_area("craft-page", ScrollAxes::Vertical, &self.scroll)
                    .size_full()
                    .p(px(PADDING))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(div().flex_none().child(self.header.clone()))
                    .child(
                        div()
                            .flex_1()
                            .flex_shrink_0()
                            .flex_basis(px(PART_MIN_HEIGHT))
                            .h(px(PART_MIN_HEIGHT))
                            .child(part),
                    ),
            )
            .child(self.scrollbar("craft-page-y"))
            .into_any_element()
    }
}

impl Render for CraftTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.state.read(cx).status();
        let content = if status != Status::Item {
            div()
                .p(px(PADDING))
                .child(self.render_notice(&status, cx))
                .into_any_element()
        } else if self.width.get(FIRST_WIDTH) >= COLUMNS_FROM {
            self.render_columns(window, cx)
        } else {
            self.render_stack(window, cx)
        };
        let theme = Theme::get(cx);
        div()
            .id("craft-tab")
            .debug_selector(|| "craft-tab".to_owned())
            .relative()
            .size_full()
            .min_h_0()
            .bg(theme.colors.background)
            .text_size(theme.text.size)
            .line_height(gpui::relative(theme.text.line_height))
            .child(self.width.probe(cx))
            .child(content)
    }
}
