//! The `PoE` 1 Add Implicit to Item dialog (upstream `Modules/AddImplicitPopup.lua`): Source
//! (Vestigial, Searing Exarch, Eater of Worlds, Custom), Sort by, and Type and Modifier, or the
//! text of a custom implicit.

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Subscription,
    Task, Window,
};
use pob_build::{
    AddImplicitRequest, ImplicitModOption, ImplicitSourceId, ImplicitSourceOptions,
    ItemImplicitOptions,
};
use pob_core::Game;
use pob_session::SessionError;
use pob_session::views::items::mod_dialogs::implicit::{
    group_key, implicit_request, pick_group, pick_mod, preview_ids, sort_groups,
};
use rubigo::{TextInput, TextInputEvent};

use super::ranking::ModRanking;
use super::{
    EditingDialog, ItemDialogEvent, apply_edit, cancel_button, card_layout, control_group,
    control_row, dialog_body, dialog_error, dialog_select, footer_button, item_modal, muted,
    preview_card, show_preview, sort_options, start_mod_dialog, text_field_row,
};
use crate::session::SessionController;
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice::Choice;
use crate::widgets::item_card::{ItemPreview, PreviewTarget};

/// The drop-downs and the text field of the dialog.
struct Controls {
    source: Choice<ImplicitSourceId>,
    sort: Choice<String>,
    group: Choice<String>,
    modifier: Choice<String>,
    custom: Entity<TextInput>,
}

/// The Add Implicit to Item dialog of an item.
pub struct ImplicitDialog {
    session: Entity<SessionController>,
    item_id: u32,
    options: Option<ItemImplicitOptions>,
    load_error: Option<String>,
    chosen_source: Option<ImplicitSourceId>,
    chosen_group: String,
    chosen_mod: String,
    controls: Controls,
    /// The shown modifier of the active source.
    modifier: Option<ImplicitModOption>,
    ranking: ModRanking<Self>,
    preview: ItemPreview,
    saving: bool,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for ImplicitDialog {}

impl EditingDialog for ImplicitDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }
}

/// A drop-down of the dialog whose chosen value `apply` takes.
fn choice<T: Clone + PartialEq + 'static>(
    (id, label): (&'static str, &'static str),
    field: fn(&Controls) -> &Choice<T>,
    apply: fn(&mut ImplicitDialog, T, &mut Context<ImplicitDialog>),
    subscriptions: &mut Vec<Subscription>,
    cx: &mut Context<ImplicitDialog>,
) -> Choice<T> {
    let (choice, subscription) = Choice::new(
        dialog_select(id, label, cx),
        move |dialog: &ImplicitDialog| Some(field(&dialog.controls)),
        move |dialog: &mut ImplicitDialog, value, cx| {
            apply(dialog, value, cx);
            dialog.refresh(cx);
        },
        cx,
    );
    subscriptions.push(subscription);
    choice
}

impl ImplicitDialog {
    /// The dialog of item `item_id`.
    pub fn new(
        session: Entity<SessionController>,
        item_id: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let custom = cx.new(|cx| TextInput::new(window, cx));
        let mut subs = vec![
            cx.observe(&session, |dialog, _, cx| dialog.refresh(cx)),
            cx.subscribe(&custom, |_, _, event: &TextInputEvent, cx| {
                if matches!(event, TextInputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let controls = Controls {
            source: choice(
                ("implicit-source", "Source"),
                |c| &c.source,
                |d, v, _| {
                    d.chosen_source = Some(v);
                    d.chosen_group.clear();
                    d.chosen_mod.clear();
                },
                &mut subs,
                cx,
            ),
            sort: choice(
                ("implicit-sort", "Sort by"),
                |c| &c.sort,
                |d, v, cx| d.ranking.set_stat(v, cx),
                &mut subs,
                cx,
            ),
            group: choice(
                ("implicit-group", "Type"),
                |c| &c.group,
                |d, v, _| {
                    d.chosen_group = v;
                    d.chosen_mod.clear();
                },
                &mut subs,
                cx,
            ),
            modifier: choice(
                ("implicit-modifier", "Modifier"),
                |c| &c.modifier,
                |d, v, _| d.chosen_mod = v,
                &mut subs,
                cx,
            ),
            custom,
        };
        let (load, ranking) = start_mod_dialog(
            &session,
            move |session| session.item_implicit_options(item_id),
            (Self::loaded, |d: &mut Self| &mut d.ranking, Self::refresh),
            cx,
        );
        Self {
            session,
            item_id,
            options: None,
            load_error: None,
            chosen_source: None,
            chosen_group: String::new(),
            chosen_mod: String::new(),
            controls,
            modifier: None,
            ranking,
            preview: ItemPreview::default(),
            saving: false,
            _load: load,
            _subscriptions: subs,
        }
    }

    fn loaded(
        &mut self,
        result: Result<ItemImplicitOptions, SessionError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(options) => self.options = Some(options),
            Err(error) => self.load_error = Some(error.to_string()),
        }
        self.refresh(cx);
    }

    /// The chosen source, else the first source.
    fn active_source(&self) -> Option<&ImplicitSourceOptions> {
        let sources = &self.options.as_ref()?.sources;
        sources
            .iter()
            .find(|entry| Some(entry.id) == self.chosen_source)
            .or_else(|| sources.first())
    }

    /// Shows the entries of the current choice and asks for the item texts that they need.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.active_source().cloned() else {
            return;
        };
        let sources: Vec<(String, ImplicitSourceId)> = self
            .options
            .iter()
            .flat_map(|options| &options.sources)
            .map(|entry| (entry.label.clone(), entry.id))
            .collect();
        let single = sources.len() <= 1;
        self.controls
            .source
            .set(sources, Some(&source.id), single, cx);
        let stat = self.ranking.stat().to_owned();
        self.controls
            .sort
            .set(sort_options(Game::Poe1), Some(&stat), false, cx);
        let keys = preview_ids(
            &source,
            &self.chosen_group,
            &self.chosen_mod,
            self.ranking.sorting(),
        );
        let (item_id, source_id) = (self.item_id, source.id);
        self.ranking.request(
            keys,
            move |session, ids| session.implicit_mod_previews(item_id, source_id, ids),
            cx,
        );
        let groups = if self.ranking.sorting() {
            sort_groups(&source.groups, |id| self.ranking.score(id))
        } else {
            source.groups.clone()
        };
        let group = pick_group(&groups, &self.chosen_group).cloned();
        let modifier = group
            .as_ref()
            .and_then(|group| pick_mod(group, &self.chosen_mod))
            .cloned();
        let group_entries: Vec<(String, String)> = groups
            .iter()
            .map(|entry| (entry.label.clone(), group_key(entry).to_owned()))
            .collect();
        let current_group = group.as_ref().map(|entry| group_key(entry).to_owned());
        let no_groups = group_entries.is_empty();
        self.controls
            .group
            .set(group_entries, current_group.as_ref(), no_groups, cx);
        let mod_entries: Vec<(String, String)> = group
            .iter()
            .flat_map(|entry| &entry.mods)
            .map(|entry| (entry.label.clone(), entry.id.clone()))
            .collect();
        let no_mods = mod_entries.is_empty();
        let current_mod = modifier.as_ref().map(|entry| entry.id.clone());
        self.controls
            .modifier
            .set(mod_entries, current_mod.as_ref(), no_mods, cx);
        let target = modifier
            .as_ref()
            .filter(|_| source.id != ImplicitSourceId::Custom)
            .and_then(|entry| self.ranking.text(&entry.id))
            .map(PreviewTarget::text);
        show_preview(
            &mut self.preview,
            target.as_ref(),
            &self.session,
            |d: &mut Self| &mut d.preview,
            cx,
        );
        self.modifier = modifier;
        cx.notify();
    }

    /// The request of the current choice, or `None` when it has nothing to add.
    fn request(&self, cx: &Context<Self>) -> Option<AddImplicitRequest> {
        let source = self.active_source()?;
        let text = self.controls.custom.read(cx).text().to_string();
        implicit_request(source.id, self.modifier.as_ref(), &text)
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self.request(cx) else {
            return;
        };
        let item_id = self.item_id;
        let session = self.session.clone();
        apply_edit(
            self,
            &session,
            move |session| session.add_item_implicit(item_id, &request),
            ItemDialogEvent::Closed,
            cx,
        );
    }
}

impl Render for ImplicitDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let source_id = self.active_source().map(|source| source.id);
        let custom = source_id == Some(ImplicitSourceId::Custom);
        let vestigial = source_id == Some(ImplicitSourceId::Vestigial);
        let mut header =
            control_group().child(control_row("Source:", self.controls.source.tagged(cx), cx));
        if !custom {
            header = header.child(control_row("Sort by:", self.controls.sort.tagged(cx), cx));
        }
        let mut body = dialog_body().child(header);
        if custom {
            body = body.child(text_field_row(
                "Modifier:",
                tagged("implicit-custom".to_owned(), self.controls.custom.clone()),
                cx,
            ));
        } else {
            let group_label = if vestigial { "Modifier:" } else { "Type:" };
            let mut fields =
                dialog_body().child(control_row(group_label, self.controls.group.tagged(cx), cx));
            if vestigial {
                let title = self
                    .modifier
                    .as_ref()
                    .and_then(|entry| entry.unique_title.as_deref());
                if let Some(title) = title {
                    fields = fields.child(muted(format!("Source: {title}"), cx));
                }
            } else {
                fields = fields.child(control_row(
                    "Modifier:",
                    self.controls.modifier.tagged(cx),
                    cx,
                ));
            }
            body = body.child(card_layout(
                fields,
                preview_card(&self.preview, &self.session, cx),
            ));
        }
        let error = self.load_error.as_deref().or(self.ranking.error());
        let can_add = self.request(cx).is_some();
        let dialog = cx.entity().downgrade();
        let add = dialog;
        item_modal("implicit-dialog", "Add Implicit to Item", cx)
            .child(body.children(dialog_error(error)))
            .footer(footer_button(
                "implicit-add",
                "Add",
                self.saving || !can_add,
                move |_, cx| {
                    let _ = add.update(cx, Self::add);
                },
            ))
            .footer(cancel_button("implicit-cancel", cx))
    }
}
