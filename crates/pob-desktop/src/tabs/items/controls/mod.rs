//! The controls of the display item of upstream `ItemsTab`, in its order: variants, sockets, the
//! row of item dialogs, influences, quality, catalyst, cluster jewel enchantments, runes, affix
//! slots, custom modifiers, cluster notable positions, and the modifier range.

mod affixes;
mod custom;
mod layout;
mod properties;
mod ranges;
mod roll;
mod runes;
mod sockets;
pub(crate) mod variants;

use gpui::{
    App, Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Subscription, Task, Window, div, prelude::FluentBuilder, px,
};
use pob_build::VariantSlot;
use pob_core::Game;
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::controls::variant_selectors;
use pob_session::views::items::mod_dialogs::ItemDialogButton;
use pob_session::{BuildSession, BuildView, SessionError};
use rubigo::Theme;

use self::affixes::AffixControls;
use self::custom::CustomControls;
use self::layout::section;
use self::properties::PropertyControls;
use self::ranges::RangeControls;
use self::runes::RuneControls;
use self::sockets::SocketControls;
use self::variants::{VariantControls, VariantOwner};
use super::dialogs::run_item_edit;
use crate::session::{EditOutcome, SessionController};

/// A dialog that the controls ask the Gear page to open.
#[derive(Debug, Clone)]
pub(super) enum ItemControlsEvent {
    /// A button of the row of item dialogs.
    Dialog(ItemDialogButton),
    /// "Add modifier...": whether the affix drop-downs give the prefixes and suffixes.
    AddModifier { crafted: bool },
    /// "Add Crucible mod...".
    Crucible,
}

/// The controls of one opened display item.
pub(super) struct ItemControls {
    session: Entity<SessionController>,
    item_id: u32,
    game: Game,
    variants: VariantControls,
    sockets: SocketControls,
    properties: PropertyControls,
    runes: RuneControls,
    affixes: AffixControls,
    custom: CustomControls,
    ranges: RangeControls,
    /// The build revision and edit state that the controls show.
    synced: Option<(u64, bool)>,
    _runes: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

static VARIANT_OWNER: VariantOwner<ItemControls> = VariantOwner {
    controls: |controls| Some(&controls.variants),
    choose: ItemControls::choose_variant,
    max_width: layout::SELECT_MAX_WIDTH,
};

impl EventEmitter<ItemControlsEvent> for ItemControls {}

impl ItemControls {
    /// The controls of display item `item_id` of `session`.
    pub(super) fn new(
        session: Entity<SessionController>,
        item_id: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = session.read(cx).active_game();
        let mut subscriptions = vec![cx.observe(&session, |controls, _, cx| controls.sync(cx))];
        let sockets = SocketControls::new(window, &mut subscriptions, cx);
        let properties = PropertyControls::new(window, &mut subscriptions, cx);
        let affixes = AffixControls::new(&session, &mut subscriptions, cx);
        let ranges = RangeControls::new(&mut subscriptions, cx);
        let runes = (game == Game::Poe2).then(|| {
            let task = session
                .read(cx)
                .query(move |session| session.list_runes(game), cx);
            cx.spawn(async move |controls, cx| {
                // Without the catalog the drop-downs show the rune names only.
                let Ok(catalog) = task.await else {
                    return;
                };
                let _ = controls.update(cx, |controls, cx| {
                    controls.runes.set_catalog(catalog);
                    controls.resync(cx);
                });
            })
        });
        let mut controls = Self {
            session,
            item_id,
            game,
            variants: VariantControls::default(),
            sockets,
            properties,
            runes: RuneControls::default(),
            affixes,
            custom: CustomControls::default(),
            ranges,
            synced: None,
            _runes: runes,
            _subscriptions: subscriptions,
        };
        controls.sync(cx);
        controls
    }

    /// The display item that the controls edit, while it is open.
    fn item<'a>(&self, cx: &'a App) -> Option<&'a DisplayItemView> {
        self.session
            .read(cx)
            .build()?
            .display_item
            .as_ref()
            .filter(|item| item.id == self.item_id)
    }

    /// Whether an edit runs, which disables the controls.
    fn busy(&self, cx: &App) -> bool {
        self.session.read(cx).has_pending_edits()
    }

    /// Whether the game data of the item is loaded.
    fn loaded(&self, cx: &App) -> bool {
        self.session.read(cx).is_data_loaded(self.game)
    }

    /// Shows the item of the current build revision.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let key = (session.build_revision(), session.has_pending_edits());
        if self.synced == Some(key) {
            return;
        }
        self.synced = Some(key);
        self.resync(cx);
    }

    /// Shows the item again, as after a failed edit that left a control on its new value.
    fn resync(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.item(cx).cloned() else {
            return;
        };
        let busy = self.busy(cx);
        let selectors = variant_selectors(&item.controls);
        self.variants.sync(selectors, busy, &VARIANT_OWNER, cx);
        SocketControls::sync(self, &item, busy, cx);
        PropertyControls::sync(self, &item, busy, cx);
        RuneControls::sync(self, &item, busy, cx);
        AffixControls::sync(self, &item, busy, cx);
        CustomControls::sync(self, cx);
        RangeControls::sync(self, &item, busy, cx);
        cx.notify();
    }

    /// Applies `work` to the build. A failed edit shows its error and the item as it was.
    fn edit(
        &mut self,
        work: impl FnOnce(&BuildSession) -> Result<BuildView, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let controls = cx.weak_entity();
        run_item_edit(
            &self.session,
            work,
            move |outcome, cx| {
                if matches!(outcome, EditOutcome::Failed(_)) {
                    let _ = controls.update(cx, Self::resync);
                }
            },
            cx,
        );
    }

    fn choose_variant(&mut self, slot: VariantSlot, variant: u32, cx: &mut Context<Self>) {
        let item_id = self.item_id;
        self.edit(
            move |session| session.set_item_variant_slot(item_id, slot, variant),
            cx,
        );
    }

    /// Applies crafting `patch` to the item.
    fn patch(&mut self, patch: pob_build::ItemCraftPatch, cx: &mut Context<Self>) {
        let item_id = self.item_id;
        self.edit(move |session| session.update_item_craft(item_id, patch), cx);
    }
}

impl Render for ItemControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(item) = self.item(cx).cloned() else {
            return div().into_any_element();
        };
        let busy = self.busy(cx);
        let loaded = self.loaded(cx);
        let variants = self.variants.drop_downs(cx);
        let theme = Theme::get(cx);
        div()
            .id("item-controls")
            .debug_selector(|| "item-controls".to_owned())
            .flex()
            .flex_col()
            .gap(px(10.))
            .text_size(theme.text.compact)
            .when(!variants.is_empty(), |controls| {
                controls.child(section().children(variants.into_iter().map(|(_, row)| row)))
            })
            .children(self.sockets.render(self.game, &item, busy, cx))
            .children(Self::render_dialog_row(&item, busy, loaded, cx))
            .children(self.properties.render(&item, cx))
            .children(self.runes.render(cx))
            .children(self.affixes.render(&item, cx))
            .child(self.custom.render(self.game, &item, busy, loaded, cx))
            .children(custom::render_positions(
                &item.craft_state.cluster_notable_positions,
                cx,
            ))
            .children(self.ranges.render(busy, cx))
            .into_any_element()
    }
}
