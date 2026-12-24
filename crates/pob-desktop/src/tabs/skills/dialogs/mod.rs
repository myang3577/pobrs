//! The dialogs of the Skills tab. The menus of a skill and of a gem open them.

pub(super) mod confirm;
mod count;
mod gem_options;
mod imbued;
mod rename;
mod weapon_sets;

use gpui::{AnyElement, AppContext};
use gpui::{AnyView, Context, Entity, EventEmitter, IntoElement, Render, Subscription, Window};
use rubigo::Modal;

use self::count::CountDialog;
use self::gem_options::GemOptionsDialog;
use self::imbued::ImbuedDialog;
use self::rename::RenameDialog;
use self::weapon_sets::WeaponSetsDialog;
use super::SkillsTab;
use super::detail::GroupIdentity;
use crate::dialogs::form_helpers::{dialog_modal_no_close, done_button};

/// The dialog closed itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DialogClosed;

/// A dialog that a menu of the page opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SkillsDialog {
    /// The name of a socket group.
    Rename(usize),
    /// The count of a gem, or of the whole group without a gem.
    Count {
        group_index: usize,
        gem_index: Option<usize>,
    },
    /// The imbued support of a `PoE` 1 group.
    Imbued(usize),
    /// The weapon sets of a `PoE` 2 group.
    WeaponSets(usize),
    /// The options of the gem lists.
    GemOptions,
}

/// The open dialog of the page.
pub(super) struct OpenDialog {
    view: AnyView,
    _closed: Subscription,
}

impl OpenDialog {
    fn new<V: Render + EventEmitter<DialogClosed>>(
        dialog: Entity<V>,
        cx: &mut Context<SkillsTab>,
    ) -> Self {
        let closed = cx.subscribe(&dialog, |tab, _, _: &DialogClosed, cx| tab.close_dialog(cx));
        Self {
            view: dialog.into(),
            _closed: closed,
        }
    }

    pub(super) fn render(&self) -> AnyElement {
        self.view.clone().into_any_element()
    }
}

impl SkillsTab {
    /// Opens `dialog`. A dialog of a group that does not exist does not open.
    pub(super) fn open_dialog(
        &mut self,
        dialog: SkillsDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        let identity = |index: usize, cx: &Context<Self>| {
            GroupIdentity::from_session(self.session.read(cx), index)
        };
        self.dialog = match dialog {
            SkillsDialog::Rename(index) => identity(index, cx).map(|group| {
                let view = cx.new(|cx| RenameDialog::new(session, group, window, cx));
                OpenDialog::new(view, cx)
            }),
            SkillsDialog::Count {
                group_index,
                gem_index,
            } => identity(group_index, cx).map(|group| {
                let view = cx.new(|cx| CountDialog::new(session, group, gem_index, window, cx));
                OpenDialog::new(view, cx)
            }),
            SkillsDialog::Imbued(index) => identity(index, cx).map(|group| {
                let view = cx.new(|cx| ImbuedDialog::new(session, group, window, cx));
                OpenDialog::new(view, cx)
            }),
            SkillsDialog::WeaponSets(index) => identity(index, cx).map(|group| {
                let view = cx.new(|cx| WeaponSetsDialog::new(session, group, cx));
                OpenDialog::new(view, cx)
            }),
            SkillsDialog::GemOptions => {
                let view = cx.new(|cx| GemOptionsDialog::new(session, window, cx));
                Some(OpenDialog::new(view, cx))
            }
        };
        cx.notify();
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }
}

fn close<V: EventEmitter<DialogClosed>>(_: &mut V, cx: &mut Context<V>) {
    cx.emit(DialogClosed);
}

/// A dialog without buttons except "Done", because its edits apply at once.
fn live_dialog<V: EventEmitter<DialogClosed> + 'static>(
    id: &'static str,
    title: &'static str,
    width_px: f32,
    cx: &Context<V>,
) -> Modal {
    dialog_modal_no_close(id, title, width_px, close, cx).footer(done_button(
        "skills-dialog-done",
        close,
        cx,
    ))
}
