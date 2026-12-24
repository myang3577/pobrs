//! The dialogs of the simulator: the method of a step, the name of a plan, and questions before
//! the user loses a plan.

use std::rc::Rc;

use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, WeakEntity, Window, div, prelude::*, px,
};
use pob_craft::method::Method;
use rubigo::{Button, Modal, TextInput};

use super::Simulator;
use crate::dialogs::form_helpers::{InputCallbacks, clamped_name_input, labeled_field};
use crate::tabs::craft::methods::{Craft, MethodList, UseMethod};
use crate::tabs::craft::shared::pick_list::{PickEvent, PickList, PickRow, closes};
use crate::tabs::craft::state::CraftState;
use crate::widgets::form::muted;

/// Width of the list of methods.
const METHODS_WIDTH: f32 = 860.;
/// Height of the list of methods.
const METHODS_HEIGHT: f32 = 560.;
/// Width of the other dialogs.
const DIALOG_WIDTH: f32 = 420.;

/// Asks for a method.
pub(super) struct MethodDialog {
    methods: Entity<MethodList>,
    state: WeakEntity<CraftState>,
    _use: Subscription,
}

impl MethodDialog {
    /// The dialog closes, then calls `on_pick`.
    pub(super) fn new(
        state: &Entity<CraftState>,
        on_pick: impl Fn(Method, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let methods = cx.new(|cx| MethodList::for_plan(state.clone(), window, cx));
        let subscription = cx.subscribe(&methods, move |dialog, _, event: &UseMethod, cx| {
            if let Craft::Method(method) = &event.0 {
                let _ = dialog.state.update(cx, CraftState::close_dialog);
                on_pick(method.clone(), cx);
            }
        });
        Self {
            methods,
            state: state.downgrade(),
            _use: subscription,
        }
    }
}

impl Render for MethodDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-sim-method", "Choose the method of the step")
            .w(px(METHODS_WIDTH))
            .initial_focus(self.methods.focus_handle(cx))
            .on_close(closes(&self.state))
            .child(div().h(px(METHODS_HEIGHT)).child(self.methods.clone()))
    }
}

/// What the name is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    /// A new saved plan, or one that replaces another.
    Save,
    /// Another name for the open saved plan.
    Rename,
}

/// Asks for the name of a plan.
struct NameDialog {
    naming: Naming,
    input: Entity<TextInput>,
    /// The name of the open saved plan.
    own: Option<String>,
    /// The names of the saved plans.
    names: Vec<String>,
    part: WeakEntity<Simulator>,
    state: WeakEntity<CraftState>,
    _input: Subscription,
}

impl NameDialog {
    fn name(&self, cx: &App) -> String {
        self.input.read(cx).text().trim().to_owned()
    }

    /// Whether another saved plan has the name.
    fn is_taken(&self, cx: &App) -> bool {
        let name = self.name(cx);
        self.own.as_ref() != Some(&name) && self.names.contains(&name)
    }

    fn can_submit(&self, cx: &App) -> bool {
        !self.name(cx).is_empty() && (self.naming == Naming::Save || !self.is_taken(cx))
    }

    fn submit(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let (name, naming) = (self.name(cx), self.naming);
        let _ = self.state.update(cx, CraftState::close_dialog);
        let _ = self.part.update(cx, |part, cx| match naming {
            Naming::Save => part.save_as(name, cx),
            Naming::Rename => {
                part.with_saved_plans(|part, _, cx| part.rename(name, cx), window, cx);
            }
        });
    }
}

impl Render for NameDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, label) = match self.naming {
            Naming::Save => ("Save the plan", "Save"),
            Naming::Rename => ("Rename the plan", "Rename"),
        };
        let taken = self.is_taken(cx);
        let note = taken.then_some(match self.naming {
            Naming::Save => "A saved plan has this name. Save replaces it.",
            Naming::Rename => "Another saved plan has this name.",
        });
        Modal::new("craft-sim-name", title)
            .w(px(DIALOG_WIDTH))
            .initial_focus(self.input.focus_handle(cx))
            .on_close(closes(&self.state))
            .child(labeled_field("Name", self.input.clone(), cx))
            .children(note.map(|note| name_note(note, cx)))
            .footer(
                Button::new("craft-sim-name-submit", label)
                    .primary()
                    .disabled(!self.can_submit(cx))
                    .on_click(cx.listener(|dialog, _, window, cx| dialog.submit(window, cx))),
            )
    }
}

fn name_note(note: &'static str, cx: &App) -> Div {
    muted(note, cx)
        .debug_selector(|| "craft-sim-name-taken".to_owned())
        .mt(px(8.))
}

/// Asks for a saved plan.
struct OpenDialog {
    picks: Entity<PickList>,
    state: WeakEntity<CraftState>,
    _pick: Subscription,
}

impl OpenDialog {
    fn new(
        part: WeakEntity<Simulator>,
        state: &Entity<CraftState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (art, names) = {
            let state = state.read(cx);
            let names = state.plans().iter().map(|plan| plan.name.clone());
            (state.art(), names.collect::<Vec<_>>())
        };
        let rows = names.iter().enumerate().map(|(key, name)| PickRow {
            key,
            group: "Saved plans".into(),
            art: None,
            title: name.clone().into(),
            color: None,
            detail: SharedString::default(),
        });
        let rows = rows.collect();
        let picks = cx.new(|cx| PickList::new("craft-sim-saved", art, rows, window, cx));
        let pick = cx.subscribe(&picks, move |dialog: &mut Self, _, event, cx| {
            if let PickEvent::Picked(key) = *event
                && let Some(name) = names.get(key)
            {
                let _ = dialog.state.update(cx, CraftState::close_dialog);
                let _ = part.update(cx, |part, cx| part.open_or_ask(name.clone(), cx));
            }
        });
        Self {
            picks,
            state: state.downgrade(),
            _pick: pick,
        }
    }
}

impl Render for OpenDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-sim-open", "Open a saved plan")
            .w(px(DIALOG_WIDTH))
            .initial_focus(self.picks.focus_handle(cx))
            .on_close(closes(&self.state))
            .child(self.picks.clone())
    }
}

type OnConfirm = Rc<dyn Fn(&mut Simulator, &mut Context<Simulator>)>;

/// Asks before the user loses a plan.
struct ConfirmDialog {
    title: &'static str,
    text: SharedString,
    label: &'static str,
    part: WeakEntity<Simulator>,
    state: WeakEntity<CraftState>,
    on_confirm: OnConfirm,
}

impl Render for ConfirmDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("craft-sim-confirm", self.title)
            .w(px(DIALOG_WIDTH))
            .on_close(closes(&self.state))
            .child(self.text.clone())
            .footer(
                Button::new("craft-sim-confirm-yes", self.label)
                    .danger()
                    .on_click(cx.listener(|dialog, _, _, cx| {
                        let _ = dialog.state.update(cx, CraftState::close_dialog);
                        let on_confirm = Rc::clone(&dialog.on_confirm);
                        let _ = dialog.part.update(cx, |part, cx| on_confirm(part, cx));
                    })),
            )
    }
}

impl Simulator {
    /// Does `go_on` with the saved plans of the settings, which another window can have changed.
    /// A switch of the game in the meantime drops it.
    fn with_saved_plans(
        &self,
        go_on: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let game = self.game;
        let read = self.state.update(cx, |state, cx| state.read_plans(cx));
        cx.spawn_in(window, async move |part, cx| {
            read.await;
            let _ = part.update_in(cx, |part, window, cx| {
                if part.game == game {
                    go_on(part, window, cx);
                }
            });
        })
        .detach();
    }

    /// Asks for a name after it read the names of the saved plans.
    fn ask_name(&self, naming: Naming, window: &Window, cx: &mut Context<Self>) {
        self.with_saved_plans(
            move |part, window, cx| part.open_name_dialog(naming, window, cx),
            window,
            cx,
        );
    }

    fn open_name_dialog(&mut self, naming: Naming, window: &mut Window, cx: &mut Context<Self>) {
        let own = self
            .desk()
            .opened
            .as_ref()
            .map(|opened| opened.name.clone());
        let (part, state) = (cx.weak_entity(), self.state.clone());
        let names = state.read(cx).plans().iter();
        let names = names.map(|plan| plan.name.clone()).collect();
        let dialog = cx.new(|cx| {
            let callbacks = InputCallbacks::new(
                |dialog: &mut NameDialog, window, cx| dialog.submit(window, cx),
                |dialog, _, cx| {
                    let _ = dialog.state.update(cx, CraftState::close_dialog);
                },
            );
            let initial = own.clone().unwrap_or_default();
            let (input, subscription) = clamped_name_input(initial, callbacks, window, cx);
            NameDialog {
                naming,
                input,
                own,
                names,
                part,
                state: state.downgrade(),
                _input: subscription,
            }
        });
        state.update(cx, |state, cx| state.open_dialog(dialog, cx));
    }

    /// Saves the plan. A plan without a name asks for one.
    pub(in crate::tabs::craft) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.desk().draft.steps.is_empty() {
            return;
        }
        match self
            .desk()
            .opened
            .as_ref()
            .map(|opened| opened.name.clone())
        {
            Some(name) => self.save_as(name, cx),
            None => self.ask_name(Naming::Save, window, cx),
        }
    }

    pub(super) fn ask_save_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_name(Naming::Save, window, cx);
    }

    pub(super) fn ask_new_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_name(Naming::Rename, window, cx);
    }

    fn confirm(
        &self,
        (title, label): (&'static str, &'static str),
        text: impl Into<SharedString>,
        on_confirm: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let dialog = ConfirmDialog {
            title,
            text: text.into(),
            label,
            part: cx.weak_entity(),
            state: self.state.downgrade(),
            on_confirm: Rc::new(on_confirm),
        };
        let dialog = cx.new(|_| dialog);
        self.state
            .update(cx, |state, cx| state.open_dialog(dialog, cx));
    }

    /// Does `go_on` now, or after the user agrees to lose the changes of the plan.
    fn after_changes(
        &mut self,
        go_on: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.has_changes() {
            let text = "The plan has changes that are not saved.";
            self.confirm(("Discard the changes?", "Discard"), text, go_on, cx);
        } else {
            go_on(self, cx);
        }
    }

    /// Starts an empty plan. It asks first when the plan has changes.
    pub(in crate::tabs::craft) fn start_new(&mut self, cx: &mut Context<Self>) {
        self.after_changes(Self::clear_plan, cx);
    }

    /// Asks for a saved plan and opens it.
    pub(super) fn ask_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = |part: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let (own, state) = (cx.weak_entity(), part.state.clone());
            let dialog = cx.new(|cx| OpenDialog::new(own, &state, window, cx));
            state.update(cx, |state, cx| state.open_dialog(dialog, cx));
        };
        self.with_saved_plans(open, window, cx);
    }

    /// Opens the saved plan `name`. It asks first when the plan has changes.
    fn open_or_ask(&mut self, name: String, cx: &mut Context<Self>) {
        self.after_changes(move |part, cx| part.open_plan(&name, cx), cx);
    }

    /// Deletes the open saved plan after a question.
    pub(super) fn ask_delete(&mut self, cx: &mut Context<Self>) {
        let Some(opened) = &self.desk().opened else {
            return;
        };
        let text = format!(
            "The saved plan “{}” is deleted. Its steps stay on the page.",
            opened.name
        );
        self.confirm(("Delete the saved plan?", "Delete"), text, Self::delete, cx);
    }
}
