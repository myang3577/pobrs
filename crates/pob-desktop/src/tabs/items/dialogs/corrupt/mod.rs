//! The Corrupt Item dialog of `PoE` 1 and the Corrupted Item dialog of `PoE` 2 (upstream
//! `ItemsTab.lua` `CorruptDisplayItem`): the implicits (or enchants) of a corruption source, or
//! the Roll Ranges multipliers of the explicit modifiers, with the card of the corrupted item.

mod panels;

use std::collections::HashMap;

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Subscription,
    Task, Window,
};
use pob_build::{CorruptItemRequest, CorruptMode, ItemCorruptOptions};
use pob_core::Game;
use pob_session::SessionError;
use pob_session::views::items::mod_dialogs::corrupt::{
    active_source, corrupt_labels, corrupt_request,
};
use rubigo::{Slider, SliderEvent, Tab, Tabs};

use super::ranking::ModRanking;
use super::{
    EditingDialog, ItemDialogEvent, apply_edit, cancel_button, card_layout, dialog_body,
    dialog_error, dialog_select, footer_button, item_modal, preview_card, show_preview,
    start_mod_dialog,
};
use crate::session::SessionController;
use crate::tabs::items::select::choice::Choice;
use crate::tabs::items::select::option_tooltips::OptionTooltips;
use crate::widgets::item_card::{ItemPreview, PreviewTarget};

/// A Roll Ranges slider of an explicit modifier.
struct RollSlider {
    slider: Entity<Slider>,
    _subscription: Subscription,
}

/// The Corrupt Item dialog of an item.
pub struct CorruptDialog {
    session: Entity<SessionController>,
    item_id: u32,
    game: Game,
    options: Option<ItemCorruptOptions>,
    load_error: Option<String>,
    mode: CorruptMode,
    chosen_source: String,
    selections: Vec<String>,
    roll_values: HashMap<usize, f64>,
    source: Choice<String>,
    sort: Choice<String>,
    /// The drop-down of each implicit slot, with the tooltips of its options.
    slots: Vec<(Choice<String>, Subscription, OptionTooltips)>,
    rolls: Vec<RollSlider>,
    ranking: ModRanking<Self>,
    /// The request whose item text the card shows, and the build revision of the text.
    preview_key: Option<(u64, CorruptItemRequest)>,
    preview: ItemPreview,
    preview_task: Option<Task<()>>,
    saving: bool,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for CorruptDialog {}

impl EditingDialog for CorruptDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }
}

impl CorruptDialog {
    /// The dialog of item `item_id` of `game`.
    pub fn new(
        session: Entity<SessionController>,
        item_id: u32,
        game: Game,
        cx: &mut Context<Self>,
    ) -> Self {
        let (source, source_sub) = Choice::new(
            dialog_select("corrupt-source", "Source", cx),
            |d: &Self| Some(&d.source),
            |d: &mut Self, value, cx| {
                d.chosen_source = value;
                d.selections.clear();
                d.refresh(cx);
            },
            cx,
        );
        let (sort, sort_sub) = Choice::new(
            dialog_select("corrupt-sort", "Sort by", cx),
            |d: &Self| Some(&d.sort),
            |d: &mut Self, value, cx| {
                d.ranking.set_stat(value, cx);
                d.refresh(cx);
            },
            cx,
        );
        let observe = cx.observe(&session, |d, _, cx| d.refresh(cx));
        let (load, ranking) = start_mod_dialog(
            &session,
            move |session| session.item_corrupt_options(item_id),
            (Self::loaded, |d: &mut Self| &mut d.ranking, Self::refresh),
            cx,
        );
        Self {
            session,
            item_id,
            game,
            options: None,
            load_error: None,
            mode: CorruptMode::Implicits,
            chosen_source: String::new(),
            selections: Vec::new(),
            roll_values: HashMap::new(),
            source,
            sort,
            slots: Vec::new(),
            rolls: Vec::new(),
            ranking,
            preview_key: None,
            preview: ItemPreview::default(),
            preview_task: None,
            saving: false,
            _load: load,
            _subscriptions: vec![source_sub, sort_sub, observe],
        }
    }

    fn loaded(&mut self, result: Result<ItemCorruptOptions, SessionError>, cx: &mut Context<Self>) {
        match result {
            Ok(options) => {
                self.rolls = options
                    .roll_ranges
                    .iter()
                    .map(|line| Self::roll_slider(line.explicit_index, line.current, cx))
                    .collect();
                self.options = Some(options);
            }
            Err(error) => self.load_error = Some(error.to_string()),
        }
        self.refresh(cx);
    }

    fn roll_slider(explicit_index: usize, current: f64, cx: &mut Context<Self>) -> RollSlider {
        let id = format!("corrupt-roll-{explicit_index}");
        let slider = cx.new(|cx| {
            Slider::new(id, 78.0, 122.0, 1.0, (current * 100.0).round(), cx)
                .aria_label("Roll range")
        });
        let subscription = cx.subscribe(&slider, move |d: &mut Self, _, event, cx| {
            let SliderEvent::Change(value) = *event else {
                return;
            };
            d.roll_values.insert(explicit_index, value / 100.0);
            d.refresh(cx);
        });
        RollSlider {
            slider,
            _subscription: subscription,
        }
    }

    /// The request of the current choices.
    fn request(&self) -> Option<CorruptItemRequest> {
        let options = self.options.as_ref()?;
        let source = active_source(options, &self.chosen_source);
        Some(corrupt_request(
            options,
            source,
            self.mode,
            &self.roll_values,
            &self.selections,
        ))
    }

    fn set_mode(&mut self, mode: CorruptMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.refresh(cx);
    }

    fn set_slot(&mut self, index: usize, id: String, cx: &mut Context<Self>) {
        if self.selections.len() <= index {
            self.selections.resize(index + 1, String::new());
        }
        self.selections[index] = id;
        self.refresh(cx);
    }

    /// Shows the controls of the current choices and asks for the item texts that they need.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.sync_controls(cx);
        self.request_previews(cx);
        self.request_card(cx);
        cx.notify();
    }

    /// Asks for the item text of the current request, for the card.
    fn request_card(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self.request() else {
            return;
        };
        let key = (self.session.read(cx).build_revision(), request);
        if self.preview_key.as_ref() == Some(&key) {
            return;
        }
        self.preview_key = Some(key.clone());
        let item_id = self.item_id;
        let request = key.1.clone();
        let task = self.session.read(cx).query(
            move |session| session.corrupt_item_preview(item_id, &request),
            cx,
        );
        self.preview_task = Some(cx.spawn(async move |dialog, cx| {
            // Without a preview text the dialog shows no card.
            let Ok(raw) = task.await else {
                return;
            };
            let _ = dialog.update(cx, |d, cx| {
                if d.preview_key.as_ref() == Some(&key) {
                    show_preview(
                        &mut d.preview,
                        Some(&PreviewTarget::text(&raw)),
                        &d.session,
                        |d: &mut Self| &mut d.preview,
                        cx,
                    );
                    cx.notify();
                }
            });
        }));
    }

    fn corrupt(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self.request() else {
            return;
        };
        let item_id = self.item_id;
        let session = self.session.clone();
        apply_edit(
            self,
            &session,
            move |session| session.corrupt_item(item_id, &request),
            ItemDialogEvent::Closed,
            cx,
        );
    }
}

impl Render for CorruptDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, implicits_tab, save) = corrupt_labels(self.game);
        let dialog = cx.entity().downgrade();
        let can_roll = self
            .options
            .as_ref()
            .is_some_and(|options| options.can_roll_ranges);
        let tabs = can_roll.then(|| {
            let tab = |id: &'static str, label: &'static str, mode: CorruptMode| {
                let dialog = dialog.clone();
                Tab::new(id, label)
                    .selected(self.mode == mode)
                    .on_click(move |_, _, cx| {
                        let _ = dialog.update(cx, |d, cx| d.set_mode(mode, cx));
                    })
            };
            Tabs::new("corrupt-mode")
                .child(tab(
                    "corrupt-tab-implicits",
                    implicits_tab,
                    CorruptMode::Implicits,
                ))
                .child(tab(
                    "corrupt-tab-rolls",
                    "Roll Ranges",
                    CorruptMode::RollRanges,
                ))
        });
        let panel = match self.mode {
            CorruptMode::Implicits => self.render_implicits(cx),
            CorruptMode::RollRanges => self.render_rolls(cx),
        };
        let error = self.load_error.as_deref().or(self.ranking.error());
        let apply = dialog;
        item_modal("corrupt-dialog", title, cx)
            .child(
                dialog_body()
                    .children(tabs)
                    .child(card_layout(
                        panel,
                        preview_card(&self.preview, &self.session, cx),
                    ))
                    .children(dialog_error(error)),
            )
            .footer(footer_button(
                "corrupt-apply",
                save,
                self.saving || self.options.is_none(),
                move |_, cx| {
                    let _ = apply.update(cx, Self::corrupt);
                },
            ))
            .footer(cancel_button("corrupt-cancel", cx))
    }
}
