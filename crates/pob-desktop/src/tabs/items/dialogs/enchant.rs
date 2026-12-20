//! The Enchant Item dialog (upstream `ItemsTab.lua` `EnchantDisplayItem`): Skill and All skills
//! for a helmet, Source, Sort by, and Enchantment, with the card of the enchanted item.

use gpui::{
    AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Subscription, Task, Window, div,
};
use pob_build::ItemEnchantmentCatalog;
use pob_core::Game;
use pob_session::SessionError;
use pob_session::views::items::mod_dialogs::enchant::{
    EnchantChoice, EnchantSelection, pick_line, preview_lines,
};
use pob_session::views::items::mod_dialogs::sort_by_score;
use rubigo::Checkbox;

use super::ranking::ModRanking;
use super::{
    EditingDialog, ItemDialogEvent, apply_edit, cancel_button, card_layout, control_group,
    control_row, dialog_body, dialog_error, dialog_select, footer_button, item_modal, preview_card,
    show_preview, sort_options, start_mod_dialog,
};
use crate::session::SessionController;
use crate::tabs::items::select::choice::Choice;
use crate::widgets::item_card::{ItemPreview, PreviewTarget};
use rubigo::TextTooltip;

/// The drop-downs of the dialog.
struct Controls {
    skill: Choice<String>,
    source: Choice<String>,
    sort: Choice<String>,
    line: Choice<String>,
}

/// The Enchant Item dialog of enchantment `slot` (0 or 1) of an item.
pub struct EnchantDialog {
    session: Entity<SessionController>,
    item_id: u32,
    slot: usize,
    catalog: Option<ItemEnchantmentCatalog>,
    load_error: Option<String>,
    choice: EnchantChoice,
    controls: Controls,
    ranking: ModRanking<Self>,
    preview: ItemPreview,
    /// The shown enchantment line.
    line: Option<String>,
    saving: bool,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for EnchantDialog {}

impl EditingDialog for EnchantDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }
}

/// A drop-down of the dialog whose chosen value `apply` takes.
fn choice(
    id: &'static str,
    label: &'static str,
    field: fn(&Controls) -> &Choice<String>,
    apply: fn(&mut EnchantDialog, String, &mut Context<EnchantDialog>),
    subscriptions: &mut Vec<Subscription>,
    cx: &mut Context<EnchantDialog>,
) -> Choice<String> {
    let (choice, subscription) = Choice::new(
        dialog_select(id, label, cx),
        move |dialog: &EnchantDialog| Some(field(&dialog.controls)),
        move |dialog: &mut EnchantDialog, value, cx| {
            apply(dialog, value, cx);
            dialog.refresh(cx);
        },
        cx,
    );
    subscriptions.push(subscription);
    choice
}

impl EnchantDialog {
    /// The dialog of enchantment `slot` of item `item_id`.
    pub fn new(
        session: Entity<SessionController>,
        item_id: u32,
        slot: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subs = vec![cx.observe(&session, |dialog, _, cx| dialog.refresh(cx))];
        let controls = Controls {
            skill: choice(
                "enchant-skill",
                "Skill",
                |c| &c.skill,
                |d, v, _| {
                    d.choice.skill = v;
                    d.choice.source.clear();
                    d.choice.line.clear();
                },
                &mut subs,
                cx,
            ),
            source: choice(
                "enchant-source",
                "Source",
                |c| &c.source,
                |d, v, _| {
                    d.choice.source = v;
                    d.choice.line.clear();
                },
                &mut subs,
                cx,
            ),
            sort: choice(
                "enchant-sort",
                "Sort by",
                |c| &c.sort,
                |d, v, cx| d.ranking.set_stat(v, cx),
                &mut subs,
                cx,
            ),
            line: choice(
                "enchant-line",
                "Enchantment",
                |c| &c.line,
                |d, v, _| d.choice.line = v,
                &mut subs,
                cx,
            ),
        };
        let (load, ranking) = start_mod_dialog(
            &session,
            move |session| session.item_enchantments(item_id),
            (Self::loaded, |d: &mut Self| &mut d.ranking, Self::refresh),
            cx,
        );
        Self {
            session,
            item_id,
            slot,
            catalog: None,
            load_error: None,
            choice: EnchantChoice::default(),
            controls,
            ranking,
            preview: ItemPreview::default(),
            line: None,
            saving: false,
            _load: load,
            _subscriptions: subs,
        }
    }

    fn loaded(
        &mut self,
        result: Result<ItemEnchantmentCatalog, SessionError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(catalog) => self.catalog = Some(catalog),
            Err(error) => self.load_error = Some(error.to_string()),
        }
        self.refresh(cx);
    }

    /// Shows the entries of the current choice and asks for the item texts that they need.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        let selection = EnchantSelection::new(catalog, &self.choice);
        let skills = selection
            .skills
            .iter()
            .map(|entry| (entry.skill.clone(), entry.skill.clone()))
            .collect();
        let skill = selection.skill.map(|entry| entry.skill.clone());
        self.controls.skill.set(skills, skill.as_ref(), false, cx);
        let sources: Vec<(String, String)> = selection
            .sources
            .iter()
            .map(|entry| (entry.label.clone(), entry.source_id.clone()))
            .collect();
        let source = selection.source.map(|entry| entry.source_id.clone());
        let single = sources.len() <= 1;
        self.controls
            .source
            .set(sources, source.as_ref(), single, cx);
        let mut lines = selection.lines().to_vec();
        let keys = preview_lines(&lines, &self.choice.line, self.ranking.sorting());
        let (item_id, slot) = (self.item_id, self.slot);
        self.ranking.request(
            keys,
            move |session, lines| session.enchant_item_previews(item_id, slot, lines),
            cx,
        );
        if self.ranking.sorting() {
            sort_by_score(&mut lines, |line| self.ranking.score(line));
        }
        self.line = pick_line(&lines, &self.choice.line).cloned();
        let options: Vec<(String, String)> = lines
            .iter()
            .map(|line| (line.clone(), line.clone()))
            .collect();
        let empty = options.is_empty();
        self.controls
            .line
            .set(options, self.line.as_ref(), empty, cx);
        let stat = self.ranking.stat().to_owned();
        self.controls
            .sort
            .set(sort_options(Game::Poe1), Some(&stat), false, cx);
        let raw = self
            .line
            .as_deref()
            .and_then(|line| self.ranking.text(line));
        let target = raw.map(PreviewTarget::text);
        show_preview(
            &mut self.preview,
            target.as_ref(),
            &self.session,
            |d: &mut Self| &mut d.preview,
            cx,
        );
        cx.notify();
    }

    fn toggle_all_skills(&mut self, all_skills: bool, cx: &mut Context<Self>) {
        self.choice = EnchantChoice {
            all_skills,
            ..EnchantChoice::default()
        };
        self.refresh(cx);
    }

    fn enchant(&mut self, line: Option<String>, cx: &mut Context<Self>) {
        let (item_id, slot) = (self.item_id, self.slot);
        let session = self.session.clone();
        apply_edit(
            self,
            &session,
            move |session| session.enchant_item(item_id, slot, line.as_deref()),
            ItemDialogEvent::Closed,
            cx,
        );
    }
}

impl Render for EnchantDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selection = self
            .catalog
            .as_ref()
            .map(|catalog| EnchantSelection::new(catalog, &self.choice));
        let skill_row = selection.as_ref().filter(|s| s.has_skills).map(|s| {
            let dialog = cx.entity().downgrade();
            let all = Checkbox::new("enchant-all-skills", "All skills:", s.all_skills)
                .label_before()
                .disabled(!s.has_used_skills)
                .on_change(move |checked, _, cx| {
                    let _ = dialog.update(cx, |d, cx| d.toggle_all_skills(*checked, cx));
                });
            control_group()
                .child(control_row("Skill:", self.controls.skill.tagged(cx), cx))
                .child(
                    div()
                        .id("enchant-all-skills-tip")
                        .debug_selector(|| "enchant-all-skills".to_owned())
                        .tooltip(|_, cx| {
                            cx.new(|_| {
                                TextTooltip(
                                    "Show all skills, not just those used by this build.".into(),
                                )
                            })
                            .into()
                        })
                        .child(all),
                )
        });
        let error = self.load_error.as_deref().or(self.ranking.error());
        let dialog = cx.entity().downgrade();
        let remove = dialog.clone();
        let line = self.line.clone();
        item_modal("enchant-dialog", "Enchant Item", cx)
            .child(
                dialog_body()
                    .children(skill_row)
                    .child(
                        control_group()
                            .child(control_row("Source:", self.controls.source.tagged(cx), cx))
                            .child(control_row("Sort by:", self.controls.sort.tagged(cx), cx)),
                    )
                    .child(card_layout(
                        control_row("Enchantment:", self.controls.line.tagged(cx), cx),
                        preview_card(&self.preview, &self.session, cx),
                    ))
                    .children(dialog_error(error)),
            )
            .footer(footer_button(
                "enchant-apply",
                "Enchant",
                self.saving || line.is_none(),
                move |_, cx| {
                    let line = line.clone();
                    let _ = dialog.update(cx, |d, cx| d.enchant(line, cx));
                },
            ))
            .footer(footer_button(
                "enchant-remove",
                "Remove",
                self.saving,
                move |_, cx| {
                    let _ = remove.update(cx, |d, cx| d.enchant(None, cx));
                },
            ))
            .footer(cancel_button("enchant-cancel", cx))
    }
}
