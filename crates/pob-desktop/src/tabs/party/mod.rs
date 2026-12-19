//! Party member buffs and enemy effects (upstream `PartyTab.lua`).

mod editors;
mod form;
mod render;
#[cfg(test)]
mod tests;

use gpui::{AppContext, Context, Entity, ScrollHandle, Subscription, Window, point, px};
use pob_core::build_xml::{PartyBox, PartyDestination};
use pob_session::edit::party::PartyEdit;
use rubigo::{Select, SelectEntry, SelectEvent};

use crate::session::SessionController;
use crate::widgets::import_code::{ImportCodeBox, ImportCodeEvent};
use editors::PartyEditors;

/// The Party tab of the active build.
pub struct PartyTab {
    session: Entity<SessionController>,
    code_box: Entity<ImportCodeBox>,
    destination: Entity<Select>,
    editors: PartyEditors,
    focused: Option<PartyBox>,
    scroll: [ScrollHandle; 2],
    generation: u64,
    _subscriptions: Vec<Subscription>,
}

impl PartyTab {
    /// Creates a Party tab that reads and edits the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code_box = cx.new(|cx| {
            ImportCodeBox::new(session.clone(), "Enter a build code/URL below:", window, cx)
        });
        let entries = PartyDestination::all()
            .map(|destination| SelectEntry::option(destination.label()))
            .into();
        let destination =
            cx.new(|cx| Select::new("party-destination", entries, cx).aria_label("Destination"));
        let subscriptions = vec![
            cx.observe_in(&session, window, |this, _, window, cx| {
                this.sync(window, cx);
            }),
            cx.observe(&code_box, |_, _, cx| cx.notify()),
            cx.subscribe(&code_box, |tab, _, event, cx| match event {
                ImportCodeEvent::Submit => tab.submit_import(cx),
                ImportCodeEvent::Read(imported) => tab.import_support(&imported.code, cx),
            }),
            cx.subscribe(&destination, Self::on_destination_event),
        ];
        let generation = session.read(cx).build_generation();
        let mut tab = Self {
            session,
            code_box,
            destination,
            editors: PartyEditors::default(),
            focused: None,
            scroll: std::array::from_fn(|_| ScrollHandle::new()),
            generation,
            _subscriptions: subscriptions,
        };
        tab.sync(window, cx);
        tab
    }

    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        self.commit_draft(cx);
        self.focused = None;
        self.reset_form(cx);
        cx.notify();
    }

    fn reset_form(&self, cx: &mut Context<Self>) {
        self.code_box.update(cx, |code, cx| code.set_text("", cx));
        for scroll in &self.scroll {
            scroll.set_offset(point(px(0.), px(0.)));
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let generation = session.build_generation();
        let destination = session
            .build()
            .map(|build| build.party.destination.as_str());
        let index = PartyDestination::all()
            .iter()
            .position(|item| Some(item.label()) == destination);
        let replaced = self.generation != generation;
        self.generation = generation;
        if replaced {
            self.reset_form(cx);
            self.focused = None;
            self.editors = PartyEditors::default();
        }
        self.destination
            .update(cx, |select, cx| select.set_selected(index, cx));
        self.sync_editors(window, cx);
        cx.notify();
    }

    fn edit(&self, edit: PartyEdit, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(move |workbench| workbench.edit_party(edit), cx);
        });
    }

    fn submit_import(&self, cx: &mut Context<Self>) {
        self.code_box.update(cx, ImportCodeBox::read);
    }

    fn import_support(&self, code: &str, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        if session.build_generation() == self.generation && session.build().is_some() {
            self.edit(
                PartyEdit::Import {
                    input: code.to_owned(),
                },
                cx,
            );
        }
    }

    fn on_destination_event(
        &mut self,
        _: Entity<Select>,
        event: &SelectEvent,
        cx: &mut Context<Self>,
    ) {
        if let SelectEvent::Change(index) = event
            && let Some(destination) = PartyDestination::all().get(*index)
        {
            self.edit(
                PartyEdit::Destination {
                    destination: destination.label().to_owned(),
                },
                cx,
            );
        }
    }
}
