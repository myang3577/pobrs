//! The Anoint Item dialog of upstream `ItemsTab`: a search of the notables of the passive tree,
//! ranked by the change of a stat for the equipped amulet. The apply button anoints the chosen
//! notable, or removes the anoint when none is chosen. The pointed notable shows the item with
//! that anoint and its stat changes.

mod hover;
mod list;
mod ranking;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Task, Window, div, px,
};
use pob_build::{AnointPatch, ItemCraftPatch, PowerStat};
use pob_session::SessionError;
use pob_session::views::items::crafting::anoint::{
    ANOINT_RANK_STATS, AnointOption, AnointRankSettings, apply_label, filter_notables,
    power_stat_label, search_placeholder,
};
use rubigo::{Checkbox, TextInput, TextInputEvent, Theme};

use self::ranking::AnointRanking;
use super::{
    EditingDialog, ItemDialogEvent, TEXT_FIELD_WIDTH, apply_patch, cancel_button, card_layout,
    control_group, dialog_body, dialog_error, dialog_select, item_modal, load, muted, preview_card,
};
use crate::session::SessionController;
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice::Choice;
use crate::tabs::tree::TreeTab;
use crate::widgets::item_card::ItemPreview;
use crate::widgets::passive_tooltip::RecipeIngredient;

/// What the Anoint Item dialog edits.
pub struct AnointTarget {
    /// The display item.
    pub item_id: u32,
    /// The anoint slot, from 0.
    pub slot: usize,
    /// The notable that the slot has now.
    pub current: Option<String>,
    /// Whether the item can rank anoints: the equipped amulet, with the game data loaded.
    pub ranked: bool,
}

/// The Anoint Item dialog.
pub struct AnointDialog {
    session: Entity<SessionController>,
    tree: Entity<TreeTab>,
    target: AnointTarget,
    notables: Vec<AnointOption>,
    load_error: Option<String>,
    /// The ranking settings, which the Gear page keeps while the build is open.
    settings: Rc<Cell<AnointRankSettings>>,
    ranking: AnointRanking,
    search: Entity<TextInput>,
    stat: Choice<PowerStat>,
    selected: Option<String>,
    /// The pointed notable.
    hovered: Option<String>,
    /// The notable of the card of the anointed item: the last pointed one.
    previewed: Option<String>,
    /// The item with the last pointed notable anointed.
    hover_preview: ItemPreview,
    hover_task: Option<Task<()>>,
    /// The ingredients of each recipe, with their icons.
    ingredients: HashMap<Vec<String>, Vec<RecipeIngredient>>,
    saving: bool,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for AnointDialog {}

impl EditingDialog for AnointDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }

    fn saving_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_stat(cx);
    }
}

impl AnointDialog {
    /// The dialog of `target`, whose ranking follows `settings`.
    pub fn new(
        session: Entity<SessionController>,
        tree: Entity<TreeTab>,
        target: AnointTarget,
        settings: Rc<Cell<AnointRankSettings>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = session.read(cx).active_game();
        let search = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder(search_placeholder(game))
                .aria_label("Search anoint notable")
        });
        let search_sub = cx.subscribe(&search, |d: &mut Self, _, event: &TextInputEvent, cx| {
            if *event == TextInputEvent::Change {
                d.clear_preview(cx);
                d.rank(true, cx);
                d.refresh_ingredients(cx);
                cx.notify();
            }
        });
        let (stat, stat_sub) = Choice::new(
            dialog_select("anoint-stat", "Anoint rank stat", cx),
            |d: &Self| Some(&d.stat),
            |d: &mut Self, stat, cx| {
                let next = AnointRankSettings {
                    stat,
                    ..d.settings.get()
                };
                d.set_settings(next, cx);
            },
            cx,
        );
        let observe = cx.observe(&session, |d: &mut Self, _, cx| d.rank(false, cx));
        let load = load(
            &session,
            move |session| session.anoint_notables(game),
            Self::loaded,
            cx,
        );
        let mut dialog = Self {
            session,
            tree,
            target,
            notables: Vec::new(),
            load_error: None,
            settings,
            ranking: AnointRanking::default(),
            search,
            stat,
            selected: None,
            hovered: None,
            previewed: None,
            hover_preview: ItemPreview::default(),
            hover_task: None,
            ingredients: HashMap::new(),
            saving: false,
            _load: load,
            _subscriptions: vec![search_sub, stat_sub, observe],
        };
        dialog.sync_stat(cx);
        dialog.rank(false, cx);
        dialog
    }

    fn loaded(&mut self, result: Result<Vec<AnointOption>, SessionError>, cx: &mut Context<Self>) {
        match result {
            Ok(notables) => self.notables = notables,
            Err(error) => self.load_error = Some(error.to_string()),
        }
        self.refresh_ingredients(cx);
    }

    /// Whether the dialog ranks the notables.
    fn ranking_on(&self) -> bool {
        self.target.ranked && self.settings.get().enabled
    }

    fn query(&self, cx: &Context<Self>) -> String {
        self.search.read(cx).text().to_string()
    }

    fn set_settings(&mut self, settings: AnointRankSettings, cx: &mut Context<Self>) {
        self.settings.set(settings);
        self.sync_stat(cx);
        self.rank(false, cx);
        self.refresh_ingredients(cx);
        cx.notify();
    }

    fn sync_stat(&mut self, cx: &mut Context<Self>) {
        let options = ANOINT_RANK_STATS
            .iter()
            .map(|stat| (power_stat_label(*stat).to_owned(), *stat))
            .collect();
        let stat = self.settings.get().stat;
        self.stat.set(options, Some(&stat), self.saving, cx);
    }

    /// Ranks the notables for the current search, stat, and build. A typed search waits a moment.
    fn rank(&mut self, typed: bool, cx: &mut Context<Self>) {
        if !self.ranking_on() {
            self.ranking.clear();
            return;
        }
        let query = self.query(cx);
        let stat = self.settings.get().stat;
        let revision = self.session.read(cx).build_revision();
        AnointRanking::request(self, (stat, self.target.slot, query, revision), typed, cx);
    }

    /// Finds the icons of the recipes that the lists show.
    fn refresh_ingredients(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let recipes: Vec<Vec<String>> = if self.ranking_on() {
            self.ranking
                .entries()
                .iter()
                .map(|entry| entry.recipe.clone())
                .collect()
        } else {
            filter_notables(&self.notables, &query)
                .into_iter()
                .map(|option| option.recipe.clone())
                .collect()
        };
        for recipe in recipes {
            if recipe.is_empty() || self.ingredients.contains_key(&recipe) {
                continue;
            }
            let found = self
                .tree
                .update(cx, |tree, cx| tree.recipe_ingredients(&recipe, cx));
            self.ingredients.insert(recipe, found);
        }
    }

    fn select(&mut self, name: String, cx: &mut Context<Self>) {
        self.selected = Some(name);
        cx.notify();
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_none() && self.target.current.is_none() {
            cx.emit(ItemDialogEvent::Closed);
            return;
        }
        let item_id = self.target.item_id;
        let patch = ItemCraftPatch {
            anoint: Some(AnointPatch {
                slot: self.target.slot,
                notable: self.selected.clone(),
            }),
            ..ItemCraftPatch::default()
        };
        let session = self.session.clone();
        apply_patch(self, &session, item_id, patch, cx);
    }

    /// "Rank by impact", the stat, and the state of the ranking.
    fn render_rank_controls(&self, cx: &mut Context<Self>) -> gpui::Div {
        let enabled = self.settings.get().enabled;
        let mut row = control_group().child(tagged(
            "anoint-rank".to_owned(),
            Checkbox::new("anoint-rank", "Rank by impact", enabled)
                .aria_label("Rank anoints by impact")
                .disabled(self.saving)
                .on_change(cx.listener(|d, checked: &bool, _, cx| {
                    let next = AnointRankSettings {
                        enabled: *checked,
                        ..d.settings.get()
                    };
                    d.set_settings(next, cx);
                })),
        ));
        if enabled {
            row = row.child(self.stat.tagged(cx));
            if self.ranking.loading() {
                row = row.child(muted("Ranking anoints...", cx));
            }
            row = row.children(dialog_error(self.ranking.error()));
        }
        row
    }
}

impl Render for AnointDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = dialog_body();
        if self.target.ranked {
            body = body.child(self.render_rank_controls(cx));
        }
        body = body
            .child(tagged("anoint-search".to_owned(), self.search.clone()).w(px(TEXT_FIELD_WIDTH)));
        if self.notables.is_empty() && !self.target.ranked {
            body = body.child(
                div()
                    .text_size(Theme::get(cx).text.small)
                    .child(muted("Passive tree search requires game data.", cx)),
            );
        }
        let list = if self.ranking_on() {
            self.render_ranked(cx)
        } else {
            let query = self.query(cx);
            self.render_manual(&query, cx)
        };
        let card = preview_card(&self.hover_preview, &self.session, cx).map(|card| {
            div()
                .debug_selector(|| "anoint-preview-card".to_owned())
                .child(card)
                .into_any_element()
        });
        body = body.child(card_layout(list, card));
        let label = apply_label(self.selected.as_deref(), self.target.current.as_deref());
        let dialog = cx.entity().downgrade();
        item_modal("anoint-dialog", "Anoint item", cx)
            .on_key_down(cx.listener(Self::on_key_down))
            .close_button(false)
            .child(body.children(dialog_error(self.load_error.as_deref())))
            .footer(tagged(
                "anoint-apply".to_owned(),
                rubigo::Button::new("anoint-apply", SharedString::from(label))
                    .disabled(self.saving)
                    .on_click(move |_, _, cx| {
                        let _ = dialog.update(cx, Self::apply);
                    }),
            ))
            .footer(cancel_button("anoint-cancel", cx))
    }
}
