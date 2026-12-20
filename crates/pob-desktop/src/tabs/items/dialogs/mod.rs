//! The dialogs of the display item of upstream `ItemsTab`: Craft Item, the item text dialog
//! (Create custom... and Edit...), and the Enchant Item, Anoint Item, Corrupt Item, Add Implicit,
//! Add Modifier, and Add Crucible Modifier dialogs.

mod add_modifier;
mod anoint;
mod corrupt;
mod craft_item;
mod crucible;
mod enchant;
mod implicit;
mod item_text;
pub(super) mod ranking;

use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Task, Window, div, px,
};
use pob_core::Game;
use pob_session::{BuildSession, BuildView, SessionError};
use rubigo::{Button, Modal, Select, Theme};

pub use self::add_modifier::AddModifierDialog;
pub use self::anoint::{AnointDialog, AnointTarget};
pub use self::corrupt::CorruptDialog;
pub use self::craft_item::CraftItemDialog;
pub use self::crucible::CrucibleDialog;
pub use self::enchant::EnchantDialog;
pub use self::implicit::ImplicitDialog;
pub use self::item_text::ItemTextDialog;
use self::ranking::ModRanking;
use super::ItemsTab;
use super::hover::tagged;
use super::select::choice;
use super::select::option_tooltips::OptionTooltips;
use crate::session::{EditOutcome, SessionController};
use crate::tabs::tree::toolbar::power_stats::item_sort_stats;
use crate::widgets::colors;
use crate::widgets::item_card::{ItemCardView, ItemPreview};

/// Width of the item dialogs.
const DIALOG_WIDTH: f32 = 720.;
/// Space between the rows of a dialog.
const ROW_GAP: f32 = 10.;
/// The widest a drop-down of a dialog grows.
const SELECT_MAX_WIDTH: f32 = 384.;
/// Width of a text field of a dialog: 20 characters, as a native text field.
pub(super) const TEXT_FIELD_WIDTH: f32 = 180.;

/// How an item dialog ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemDialogEvent {
    /// The dialog closed.
    Closed,
    /// The dialog closed after it opened a new display item.
    Opened,
    /// The dialog closed after it opened a new display item whose text needs an edit.
    OpenedForTextEdit,
}

impl ItemsTab {
    /// Shows `dialog` until it closes. A new item whose text needs an edit opens in the item text
    /// dialog.
    pub(super) fn open_dialog<D: Render + EventEmitter<ItemDialogEvent>>(
        &mut self,
        dialog: Entity<D>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscription = cx.subscribe_in(&dialog, window, |tab, _, event, window, cx| {
            tab.dialog = None;
            if *event != ItemDialogEvent::Closed {
                tab.open_count += 1;
            }
            if *event == ItemDialogEvent::OpenedForTextEdit {
                tab.edit_display_text(window, cx);
            }
            cx.notify();
        });
        self.dialog = Some((dialog.into(), subscription));
        cx.notify();
    }
}

/// The choices of the Sort by drop-down of a modifier dialog: `Default`, then the stats of
/// upstream `buildModSortList`.
pub(super) fn sort_options(game: Game) -> Vec<(String, String)> {
    std::iter::once(("Default".to_owned(), String::new()))
        .chain(
            item_sort_stats(game)
                .into_iter()
                .map(|(label, stat)| (label.to_owned(), stat.to_owned())),
        )
        .collect()
}

/// The body of a dialog: its rows, one below the other.
fn dialog_body() -> Div {
    div().flex().flex_col().gap(px(ROW_GAP))
}

/// A row of controls side by side, wrapped when they do not fit.
fn control_group() -> Div {
    div().flex().flex_wrap().items_center().gap(px(7.))
}

/// A drop-down of a dialog. It is at least as wide as its widest option, as a native drop-down.
fn dialog_select(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    cx: &mut App,
) -> Entity<Select> {
    let fit =
        |select: Select, _: &mut Context<Select>| select.fit_widest_option(px(SELECT_MAX_WIDTH));
    choice::select_with(id, aria_label, fit, cx)
}

/// A drop-down of a dialog whose options show `tooltips`.
fn tooltip_select<V: 'static>(
    (id, aria_label): (&str, &str),
    tooltips: &OptionTooltips,
    session: &Entity<SessionController>,
    cx: &mut Context<V>,
) -> Entity<Select> {
    let (tooltips, session) = (tooltips.clone(), session.clone());
    let owner = cx.entity().downgrade();
    let configure = move |select: Select, cx: &mut Context<Select>| {
        let select = select.fit_widest_option(px(SELECT_MAX_WIDTH));
        tooltips.attach(select, session, owner, cx)
    };
    choice::select_with(id.to_owned(), aria_label.to_owned(), configure, cx)
}

/// A drop-down with its label before it.
fn control_row(label: impl Into<SharedString>, control: impl IntoElement, cx: &App) -> Div {
    labeled(label, cx).child(div().flex_1().max_w(px(SELECT_MAX_WIDTH)).child(control))
}

/// A text field with its label before it.
fn text_field_row(label: impl Into<SharedString>, field: impl IntoElement, cx: &App) -> Div {
    labeled(label, cx).child(div().flex_none().w(px(TEXT_FIELD_WIDTH)).child(field))
}

/// A row of `label`, with the control after it at the end of the row.
fn labeled(label: impl Into<SharedString>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .text_size(theme.text.compact)
        .child(label.into())
}

/// The controls of a dialog with the card of the chosen item text beside them.
fn card_layout(content: impl IntoElement, card: Option<AnyElement>) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(ROW_GAP))
                .flex_1()
                .min_w_0()
                .child(content),
        )
        .children(card)
}

/// Runs read-only `work` and gives its result to `loaded` of dialog `V`.
fn load<V: 'static, T: Send + 'static>(
    session: &Entity<SessionController>,
    work: impl FnOnce(&BuildSession) -> Result<T, SessionError> + Send + 'static,
    loaded: fn(&mut V, Result<T, SessionError>, &mut Context<V>),
    cx: &mut Context<V>,
) -> Task<()> {
    let task = session.read(cx).query(work, cx);
    cx.spawn(async move |view, cx| {
        let result = task.await;
        let _ = view.update(cx, |view, cx| {
            loaded(view, result, cx);
            cx.notify();
        });
    })
}

/// The card view of the item that `preview` shows, with element ID `id`.
fn preview_card_view(
    preview: &ItemPreview,
    id: &'static str,
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<ItemCardView> {
    let target = preview.target()?;
    let computed = preview.card().cloned();
    let art = super::display::active_item_art(
        session,
        &target.raw,
        target.base.as_ref().map(|(name, _)| name.as_str()),
        computed.as_ref().and_then(|card| card.base_id.as_deref()),
        cx,
    );
    Some(
        ItemCardView::new(target.raw.clone(), computed)
            .id(id)
            .manifest(super::display::game_manifest(session, cx))
            .item_art(art)
            .diffs(preview.diffs())
            .skills(preview.skills()),
    )
}

/// The card of the item that `preview` shows.
fn preview_card(
    preview: &ItemPreview,
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<AnyElement> {
    let card = preview_card_view(preview, "item-dialog-card", session, cx)?;
    Some(div().flex_none().child(card).into_any_element())
}

/// A muted line of text.
fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_color(Theme::get(cx).colors.text_muted)
        .child(text.into())
}

/// The error of a dialog, if any.
fn dialog_error(error: Option<&str>) -> Option<Div> {
    error.map(|error| div().text_color(colors::danger()).child(error.to_owned()))
}

/// A footer button with a debug selector of its `id`.
fn footer_button(
    id: &'static str,
    label: &'static str,
    disabled: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    tagged(
        id.to_owned(),
        Button::new(id, label)
            .disabled(disabled)
            .on_click(move |_, window, cx| on_click(window, cx)),
    )
}

/// A dialog of the display item, which Escape and Close close.
fn item_modal<D: EventEmitter<ItemDialogEvent>>(
    id: &'static str,
    title: impl Into<SharedString>,
    cx: &Context<D>,
) -> Modal {
    let dialog = cx.weak_entity();
    Modal::new(id, title)
        .w(px(DIALOG_WIDTH))
        .on_close(move |_, cx| {
            let _ = dialog.update(cx, |_, cx| cx.emit(ItemDialogEvent::Closed));
        })
}

/// The Cancel button of a dialog.
fn cancel_button<D: EventEmitter<ItemDialogEvent>>(id: &'static str, cx: &Context<D>) -> Div {
    let dialog = cx.weak_entity();
    footer_button(id, "Cancel", false, move |_, cx| {
        let _ = dialog.update(cx, |_, cx| cx.emit(ItemDialogEvent::Closed));
    })
}

/// The functions of a modifier dialog `V` of item options `T`: `loaded` takes the options,
/// `ranking` finds the ranking, and `refresh` shows new previews and changes.
type ModDialogFns<V, T> = (
    fn(&mut V, Result<T, SessionError>, &mut Context<V>),
    fn(&mut V) -> &mut ModRanking<V>,
    fn(&mut V, &mut Context<V>),
);

/// Starts modifier dialog `V`: loads its item options with `work` and makes its ranking.
fn start_mod_dialog<V: 'static, T: Send + 'static>(
    session: &Entity<SessionController>,
    work: impl FnOnce(&BuildSession) -> Result<T, SessionError> + Send + 'static,
    (loaded, ranking, refresh): ModDialogFns<V, T>,
    cx: &mut Context<V>,
) -> (Task<()>, ModRanking<V>) {
    let load = load(session, work, loaded, cx);
    (load, ModRanking::new(session.clone(), ranking, refresh))
}

/// A dialog that edits the build and shows while its edit runs.
trait EditingDialog: EventEmitter<ItemDialogEvent> + Sized {
    /// Whether the edit of the dialog runs.
    fn saving(&mut self) -> &mut bool;

    /// Shows a start or an end of the edit in the controls of the dialog.
    fn saving_changed(&mut self, _cx: &mut Context<Self>) {}
}

/// Sets whether the edit of `dialog` runs.
fn set_saving<D: EditingDialog>(dialog: &mut D, saving: bool, cx: &mut Context<D>) {
    *dialog.saving() = saving;
    dialog.saving_changed(cx);
    cx.notify();
}

/// Applies `work` to the build. The dialog closes with `done` when the edit applies; a failed edit
/// shows its error and keeps the dialog open.
fn apply_edit<D: EditingDialog>(
    dialog: &mut D,
    session: &Entity<SessionController>,
    work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
    done: ItemDialogEvent,
    cx: &mut Context<D>,
) {
    set_saving(dialog, true, cx);
    let dialog = cx.weak_entity();
    run_item_edit(
        session,
        work,
        move |outcome, cx| {
            let _ = dialog.update(cx, |dialog, cx| {
                set_saving(dialog, false, cx);
                if outcome == EditOutcome::Applied {
                    cx.emit(done);
                }
            });
        },
        cx,
    );
}

/// Applies crafting `patch` to item `item_id`, as [`apply_edit`] does, and closes the dialog.
fn apply_patch<D: EditingDialog>(
    dialog: &mut D,
    session: &Entity<SessionController>,
    item_id: u32,
    patch: pob_build::ItemCraftPatch,
    cx: &mut Context<D>,
) {
    apply_edit(
        dialog,
        session,
        move |session| session.update_item_craft(item_id, patch),
        ItemDialogEvent::Closed,
        cx,
    );
}

/// Applies `work` to the build of `session`. A failed edit shows its error. `done` gets the
/// outcome after the session took it.
pub(super) fn run_item_edit(
    session: &Entity<SessionController>,
    work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
    done: impl FnOnce(EditOutcome, &mut App) + 'static,
    cx: &mut App,
) {
    session.update(cx, |session, cx| {
        session.run_edit_then(
            work,
            move |outcome, session, cx| {
                if let EditOutcome::Failed(message) = &outcome {
                    session.set_error(message.clone(), cx);
                }
                cx.defer(move |cx| done(outcome, cx));
            },
            cx,
        );
    });
}
