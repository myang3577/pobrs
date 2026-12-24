//! The commands of the Craft page that are not tied to one row. The shell sends them here while the
//! page shows.

use gpui::{App, Context, Entity, Render, Window, actions};

use super::calculator::Calculator;
use super::parts::{CALCULATOR, SIMULATOR};
use super::simulator::{
    AddCraftPlanStep, NewCraftPlan, RunCraftPlan, SaveCraftPlan, Simulator, StopCraftPlan,
};
use super::state::Status;
use super::{CraftTab, header, prices};

actions!(
    craft,
    [
        /// Choose the base of the item on the Craft page.
        ChooseBase,
        /// Copy an item of the build to the Craft page.
        TakeFromBuild,
        /// Add the item of the Craft page to the build.
        AddToBuild,
        /// Put the item of the Craft page in place of the build item that it came from.
        ReplaceInBuild,
        /// Add a modifier to the item of the Craft page.
        AddCraftModifier,
        /// Open the prices and assumptions of the Craft page.
        OpenPrices,
        /// Undo the last crafting step.
        UndoCraft,
        /// Do the last undone crafting step again.
        RedoCraft,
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

    pub(crate) fn undo(&mut self, _: &UndoCraft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_history(pob_session::crafting::bench::CraftingBench::undo, cx);
    }

    pub(crate) fn redo(&mut self, _: &RedoCraft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_history(pob_session::crafting::bench::CraftingBench::redo, cx);
    }

    pub(crate) fn restart(&mut self, _: &RestartCraft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_history(pob_session::crafting::bench::CraftingBench::restart, cx);
    }

    /// Whether the Calculator shows, so that its commands have a handler.
    pub(crate) fn shows_calculator(&self, cx: &App) -> bool {
        self.shows_part(CALCULATOR, cx)
    }

    /// Whether the Simulator shows, so that its commands have a handler.
    pub(crate) fn shows_simulator(&self, cx: &App) -> bool {
        self.shows_part(SIMULATOR, cx)
    }

    fn shows_part(&self, at: usize, cx: &App) -> bool {
        self.shown == at && self.state.read(cx).status() == Status::Item
    }

    /// The view of the part at `at`, after the user opened it.
    fn part<P: Render>(&self, at: usize) -> Option<Entity<P>> {
        self.views[at].clone()?.downcast().ok()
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
        if let Some(calculator) = self.part(CALCULATOR) {
            calculator.update(cx, update);
        }
    }

    pub(crate) fn run_plan(&mut self, _: &RunCraftPlan, _: &mut Window, cx: &mut Context<Self>) {
        self.update_simulator(Simulator::run, cx);
    }

    pub(crate) fn stop_plan(&mut self, _: &StopCraftPlan, _: &mut Window, cx: &mut Context<Self>) {
        self.update_simulator(Simulator::stop, cx);
    }

    pub(crate) fn new_plan(&mut self, _: &NewCraftPlan, _: &mut Window, cx: &mut Context<Self>) {
        self.update_simulator(Simulator::start_new, cx);
    }

    pub(crate) fn add_plan_step(
        &mut self,
        _: &AddCraftPlanStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_simulator(|part, cx| part.pick_method(None, window, cx), cx);
    }

    pub(crate) fn save_plan(
        &mut self,
        _: &SaveCraftPlan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_simulator(|part, cx| part.save(window, cx), cx);
    }

    fn update_simulator(
        &self,
        update: impl FnOnce(&mut Simulator, &mut Context<Simulator>),
        cx: &mut Context<Self>,
    ) {
        if let Some(simulator) = self.part(SIMULATOR) {
            simulator.update(cx, update);
        }
    }
}
