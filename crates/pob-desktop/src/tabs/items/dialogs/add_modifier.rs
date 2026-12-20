//! The Add Modifier to Item dialog of upstream `ItemsTab`
//! (`ItemsTabClass:AddCustomModifierToDisplayItem`): a source, a sort, and a modifier of the
//! source with the card of the item that it gives, or the text of a custom modifier.

use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Subscription,
    Task, Window,
};
use pob_build::{AffixSource, ApplyAffixRequest, ItemAffixPool, ItemCraftPatch, TaggedModLine};
use pob_core::Game;
use pob_session::SessionError;
use pob_session::views::items::crafting::add_modifier::{
    ModifierEntry, ModifierSourceId, entry_tag, modifier_entries, modifier_sources, source_query,
};
use pob_session::views::items::mod_dialogs::sort_by_score;
use rubigo::{TextInput, TextInputEvent};

use super::super::hover::tagged;
use super::super::select::choice::Choice;
use super::super::select::option_tooltips::OptionTooltips;
use super::ranking::ModRanking;
use super::tooltip_select;
use super::{EditingDialog, ItemDialogEvent, apply_edit, apply_patch, sort_options};
use super::{cancel_button, card_layout, control_group, control_row, dialog_body, dialog_error};
use super::{dialog_select, footer_button, item_modal, preview_card, show_preview, text_field_row};
use crate::session::SessionController;
use crate::widgets::item_card::{ItemPreview, PreviewTarget};

/// The Add Modifier to Item dialog of an item.
pub struct AddModifierDialog {
    game: Game,
    session: Entity<SessionController>,
    item_id: u32,
    /// Whether the affix drop-downs give the prefixes and suffixes of the item.
    crafted: bool,
    /// The sources that have modifiers for the item, once the whole pool loads.
    available: Option<Vec<AffixSource>>,
    chosen_source: Option<ModifierSourceId>,
    /// The pool of the shown source.
    pool: Option<(ModifierSourceId, ItemAffixPool)>,
    load_error: Option<String>,
    chosen_tier: String,
    entries: Vec<ModifierEntry>,
    source: Choice<ModifierSourceId>,
    sort: Choice<String>,
    modifier: Choice<String>,
    /// The tooltips of the options of the modifier drop-down.
    modifier_tooltips: OptionTooltips,
    custom: Entity<TextInput>,
    ranking: ModRanking<Self>,
    preview: ItemPreview,
    saving: bool,
    /// The source whose pool loads (`None` for the whole pool), and its task.
    load: Option<(Option<ModifierSourceId>, Task<()>)>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for AddModifierDialog {}

impl EditingDialog for AddModifierDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }
}

impl AddModifierDialog {
    /// The dialog of item `item_id`. A `crafted` item has no Prefix or Suffix source.
    pub fn new(
        session: Entity<SessionController>,
        item_id: u32,
        crafted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = session.read(cx).active_game();
        let (source, source_sub) = Choice::new(
            dialog_select("modifier-source", "Source", cx),
            |d: &Self| Some(&d.source),
            |d: &mut Self, source, cx| {
                d.chosen_source = Some(source);
                d.chosen_tier.clear();
                d.refresh(cx);
            },
            cx,
        );
        let (sort, sort_sub) = Choice::new(
            dialog_select("modifier-sort", "Sort by", cx),
            |d: &Self| Some(&d.sort),
            |d: &mut Self, stat, cx| {
                d.ranking.set_stat(stat, cx);
                d.refresh(cx);
            },
            cx,
        );
        let modifier_tooltips = OptionTooltips::default();
        let (modifier, modifier_sub) = Choice::new(
            tooltip_select(
                ("modifier-entry", "Modifier"),
                &modifier_tooltips,
                &session,
                cx,
            ),
            |d: &Self| Some(&d.modifier),
            |d: &mut Self, tier, cx| {
                d.chosen_tier = tier;
                d.refresh(cx);
            },
            cx,
        );
        let custom = cx.new(|cx| TextInput::new(window, cx).aria_label("Modifier"));
        let custom_sub = cx.subscribe(&custom, |_, _, event: &TextInputEvent, cx| {
            if *event == TextInputEvent::Change {
                cx.notify();
            }
        });
        let mut dialog = Self {
            ranking: ModRanking::new(
                session.clone(),
                |d: &mut Self| &mut d.ranking,
                Self::refresh,
            ),
            session,
            item_id,
            game,
            crafted,
            available: None,
            chosen_source: None,
            pool: None,
            load_error: None,
            chosen_tier: String::new(),
            entries: Vec::new(),
            source,
            sort,
            modifier,
            modifier_tooltips,
            custom,
            preview: ItemPreview::default(),
            saving: false,
            load: None,
            _subscriptions: vec![source_sub, sort_sub, modifier_sub, custom_sub],
        };
        dialog.refresh(cx);
        dialog
    }

    /// The chosen source, or else the first source. `None` until the sources load.
    fn shown_source(&self) -> Option<ModifierSourceId> {
        let available = self.available.as_ref()?;
        self.chosen_source.or_else(|| {
            modifier_sources(self.game, available, self.crafted)
                .first()
                .map(|source| source.id)
        })
    }

    /// Loads the whole pool, which lists the sources of the item, and then the pool of the
    /// shown source.
    fn load_pool(&mut self, cx: &mut Context<Self>) {
        if self.load_error.is_some() {
            return;
        }
        let wanted = if self.available.is_some() {
            match self.shown_source() {
                Some(ModifierSourceId::Custom) | None => return,
                source => source,
            }
        } else {
            None
        };
        let loaded = self.pool.as_ref().map(|(at, _)| Some(*at));
        let loading = self.load.as_ref().map(|(at, _)| *at);
        if (wanted.is_some() && loaded == Some(wanted)) || loading == Some(wanted) {
            return;
        }
        let (item_id, query) = (self.item_id, source_query(wanted));
        let task = self.session.read(cx).query(
            move |session| session.available_item_affixes(item_id, &query),
            cx,
        );
        let task = cx.spawn(async move |dialog, cx| {
            let result = task.await;
            let _ = dialog.update(cx, |dialog, cx| dialog.loaded(wanted, result, cx));
        });
        self.load = Some((wanted, task));
    }

    /// Takes the pool of `source`, or the sources of the whole pool for `None`.
    fn loaded(
        &mut self,
        source: Option<ModifierSourceId>,
        result: Result<ItemAffixPool, SessionError>,
        cx: &mut Context<Self>,
    ) {
        self.load = None;
        match (result, source) {
            (Ok(pool), Some(source)) => self.pool = Some((source, pool)),
            (Ok(pool), None) => self.available = Some(pool.sources),
            (Err(error), _) => self.load_error = Some(error.to_string()),
        }
        self.refresh(cx);
    }

    /// The chosen modifier, or else the first one.
    fn selected(&self) -> Option<&ModifierEntry> {
        self.entries
            .iter()
            .find(|entry| entry.tier.id == self.chosen_tier)
            .or_else(|| self.entries.first())
    }

    /// Shows the current choices and asks for the item texts that they need.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.load_pool(cx);
        let source = self.shown_source();
        let sources: Vec<(String, ModifierSourceId)> = self
            .available
            .as_deref()
            .map_or_else(Vec::new, |available| {
                modifier_sources(self.game, available, self.crafted)
            })
            .into_iter()
            .map(|entry| (entry.label.to_owned(), entry.id))
            .collect();
        let single = sources.len() <= 1;
        self.source.set(sources, source.as_ref(), single, cx);
        let stat = self.ranking.stat().to_owned();
        self.sort
            .set(sort_options(self.game), Some(&stat), false, cx);
        let mut entries = match (&self.pool, source) {
            (Some((at, pool)), Some(source)) if *at == source => {
                modifier_entries(source, &pool.groups)
            }
            _ => Vec::new(),
        };
        let selected_id = entries
            .iter()
            .find(|entry| entry.tier.id == self.chosen_tier)
            .or_else(|| entries.first())
            .map(|entry| entry.tier.id.clone());
        let keys: Vec<String> = if self.ranking.sorting() {
            entries.iter().map(|entry| entry.tier.id.clone()).collect()
        } else {
            selected_id.iter().cloned().collect()
        };
        let item_id = self.item_id;
        self.ranking.request(
            keys,
            move |session, ids| session.item_affix_previews(item_id, ids),
            cx,
        );
        if self.ranking.sorting() {
            sort_by_score(&mut entries, |entry| self.ranking.score(&entry.tier.id));
        }
        self.entries = entries;
        let options: Vec<(String, String)> = self
            .entries
            .iter()
            .map(|entry| (entry.label.clone(), entry.tier.id.clone()))
            .collect();
        let selected = self.selected().map(|entry| entry.tier.id.clone());
        let none = options.is_empty();
        self.modifier_tooltips.set_modifiers(
            self.entries
                .iter()
                .map(|entry| Some((entry.tier.id.clone(), entry.tier.lines.clone()))),
            Arc::new(move |session, ids| session.item_affix_previews(item_id, ids)),
            self.session.read(cx).build_revision(),
        );
        self.modifier.set(options, selected.as_ref(), none, cx);
        let target = selected
            .filter(|_| source != Some(ModifierSourceId::Custom))
            .and_then(|id| self.ranking.text(&id))
            .map(|text| {
                let mut target = PreviewTarget::text(text);
                target.slot = self.ranking.slot().map(str::to_owned);
                target
            });
        let session = self.session.clone();
        show_preview(
            &mut self.preview,
            target.as_ref(),
            &session,
            |d: &mut Self| &mut d.preview,
            cx,
        );
        cx.notify();
    }

    /// Whether the dialog has a modifier to add.
    fn can_add(&self, cx: &Context<Self>) -> bool {
        if self.shown_source() == Some(ModifierSourceId::Custom) {
            !self.custom.read(cx).text().trim().is_empty()
        } else {
            self.selected().is_some()
        }
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let item_id = self.item_id;
        let session = self.session.clone();
        if self.shown_source() == Some(ModifierSourceId::Custom) {
            let text = self.custom.read(cx).text().trim().to_owned();
            let patch = ItemCraftPatch {
                add_mod: Some(TaggedModLine {
                    tag: "custom".to_owned(),
                    text,
                }),
                ..ItemCraftPatch::default()
            };
            apply_patch(self, &session, item_id, patch, cx);
            return;
        }
        let Some(entry) = self.selected() else {
            return;
        };
        let request = ApplyAffixRequest {
            affix_id: entry.tier.id.clone(),
            tag: entry_tag(&entry.group),
        };
        apply_edit(
            self,
            &session,
            move |session| session.apply_item_affix(item_id, &request),
            ItemDialogEvent::Closed,
            cx,
        );
    }
}

impl Render for AddModifierDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let custom = self.shown_source() == Some(ModifierSourceId::Custom);
        let mut header = control_group().child(control_row("Source:", self.source.tagged(cx), cx));
        if !custom {
            header = header.child(control_row("Sort by:", self.sort.tagged(cx), cx));
        }
        let mut body = dialog_body().child(header);
        if custom {
            body = body.child(text_field_row(
                "Modifier:",
                tagged("modifier-custom".to_owned(), self.custom.clone()),
                cx,
            ));
        } else {
            body = body.child(card_layout(
                control_row("Modifier:", self.modifier.tagged(cx), cx),
                preview_card(&self.preview, &self.session, cx),
            ));
        }
        let error = self.load_error.as_deref().or(self.ranking.error());
        let can_add = self.can_add(cx);
        let dialog = cx.entity().downgrade();
        item_modal("add-modifier-dialog", "Add Modifier to Item", cx)
            .child(body.children(dialog_error(error)))
            .footer(footer_button(
                "modifier-add",
                "Add",
                self.saving || !can_add,
                move |_, cx| {
                    let _ = dialog.update(cx, Self::add);
                },
            ))
            .footer(cancel_button("modifier-cancel", cx))
    }
}
