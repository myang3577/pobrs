//! The commands of the Crafting page that are not tied to one row. The shell sends them here while
//! the page shows.

use gpui::{App, Context, Window, actions};

use super::calculator::Calculator;
use super::parts::CALCULATOR;
use super::state::Status;
use super::{CraftTab, header, prices};

actions!(
    craft,
    [
        /// Choose the base of the item on the Crafting page.
        ChooseBase,
        /// Copy an item of the build to the Crafting page.
        TakeFromBuild,
        /// Add the item of the Crafting page to the build.
        AddToBuild,
        /// Put the item of the Crafting page in place of the build item that it came from.
        ReplaceInBuild,
        /// Add a modifier to the item of the Crafting page.
        AddCraftModifier,
        /// Open the prices and assumptions of the Crafting page.
        OpenPrices,
        /// Go back to the item before the first crafting step.
        RestartCraft,
        /// Compare the methods for the goal of the Calculator.
        Calculate,
        /// Stop the calculation of the Calculator.
        CancelCalculation,
    ]
);

impl CraftTab {
    pub(crate) fn choose_base(
        &mut self,
        _: &ChooseBase,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        header::open_base_picker(&self.state, window, cx);
    }

    pub(crate) fn take_from_build(
        &mut self,
        _: &TakeFromBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        header::open_build_items(&self.state, window, cx);
    }

    pub(crate) fn add_to_build(&mut self, _: &AddToBuild, _: &mut Window, cx: &mut Context<Self>) {
        self.state
            .update(cx, |state, cx| state.send_to_build(false, cx));
    }

    pub(crate) fn replace_in_build(
        &mut self,
        _: &ReplaceInBuild,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state
            .update(cx, |state, cx| state.send_to_build(true, cx));
    }

    pub(crate) fn add_modifier(
        &mut self,
        _: &AddCraftModifier,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        header::open_mod_picker(&self.state, window, cx);
    }

    pub(crate) fn open_prices(
        &mut self,
        _: &OpenPrices,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        prices::open_prices(&self.state, window, cx);
    }

    /// Undoes the last crafting step.
    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        self.move_history(pob_session::crafting::bench::CraftingBench::undo, cx);
    }

    /// Does the last undone crafting step again.
    pub(crate) fn redo(&mut self, cx: &mut Context<Self>) {
        self.move_history(pob_session::crafting::bench::CraftingBench::redo, cx);
    }

    pub(crate) fn restart(&mut self, _: &RestartCraft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_history(pob_session::crafting::bench::CraftingBench::restart, cx);
    }

    /// Whether the Calculator shows, so that its commands have a handler.
    pub(crate) fn shows_calculator(&self, cx: &App) -> bool {
        self.shown == CALCULATOR && self.state.read(cx).status() == Status::Item
    }

    pub(crate) fn calculate(&mut self, _: &Calculate, _: &mut Window, cx: &mut Context<Self>) {
        self.update_calculator(Calculator::calculate, cx);
    }

    pub(crate) fn cancel_calculation(
        &mut self,
        _: &CancelCalculation,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_calculator(Calculator::cancel, cx);
    }

    fn update_calculator(
        &self,
        update: fn(&mut Calculator, &mut Context<Calculator>),
        cx: &mut Context<Self>,
    ) {
        let view = self.views[CALCULATOR].clone();
        if let Some(Ok(calculator)) = view.map(gpui::AnyView::downcast::<Calculator>) {
            calculator.update(cx, update);
        }
    }
}
