//! The Add Crucible Modifier to Item dialog: a modifier for each of the five Crucible nodes of a
//! `PoE` 1 item, the card of the item with the modifier of a pointed node beside them, and the card
//! of the item with all chosen modifiers below.

use std::sync::Arc;

use gpui::{
    Context, Entity, EventEmitter, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Subscription, Task, Window, div,
};
use pob_build::{CrucibleNode, ItemCraftPatch};
use pob_session::SessionError;

use super::super::select::{choice::Choice, option_tooltips::OptionTooltips};
use super::{
    EditingDialog, ItemDialogEvent, apply_patch, cancel_button, card_layout, control_row,
    dialog_body, dialog_error, footer_button, item_modal, load, preview_card, show_preview,
    tooltip_select,
};
use crate::session::SessionController;
use crate::widgets::item_card::{ItemCardView, ItemPreview, PreviewTarget};

/// The number of Crucible nodes.
const NODES: usize = 5;

/// The drop-down of a node.
struct NodeField {
    choice: Choice<String>,
    /// The tooltips of the options: the lines of each modifier.
    tooltips: OptionTooltips,
    _subscription: Subscription,
}

/// The Add Crucible Modifier to Item dialog of an item.
pub struct CrucibleDialog {
    session: Entity<SessionController>,
    item_id: u32,
    nodes: Vec<CrucibleNode>,
    load_error: Option<String>,
    draft: [String; NODES],
    fields: Vec<NodeField>,
    /// The modifier of the pointed node.
    hovered: Option<String>,
    /// The item with the modifier of the pointed node.
    hover_preview: ItemPreview,
    hover_task: Option<Task<()>>,
    /// The item with the chosen modifiers.
    preview: ItemPreview,
    preview_task: Option<Task<()>>,
    saving: bool,
    _load: Task<()>,
}

impl EventEmitter<ItemDialogEvent> for CrucibleDialog {}

impl EditingDialog for CrucibleDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }
}

impl CrucibleDialog {
    /// The dialog of item `item_id`.
    pub fn new(session: Entity<SessionController>, item_id: u32, cx: &mut Context<Self>) -> Self {
        let fields = (0..NODES)
            .map(|index| Self::field(index, &session, cx))
            .collect();
        let load = load(
            &session,
            move |session| session.crucible_nodes(item_id),
            Self::loaded,
            cx,
        );
        Self {
            session,
            item_id,
            nodes: Vec::new(),
            load_error: None,
            draft: Default::default(),
            fields,
            hovered: None,
            hover_preview: ItemPreview::default(),
            hover_task: None,
            preview: ItemPreview::default(),
            preview_task: None,
            saving: false,
            _load: load,
        }
    }

    fn field(
        index: usize,
        session: &Entity<SessionController>,
        cx: &mut Context<Self>,
    ) -> NodeField {
        let (id, label) = (
            format!("crucible-node-{index}"),
            format!("Node {}", index + 1),
        );
        let tooltips = OptionTooltips::default();
        let (choice, subscription) = Choice::new(
            tooltip_select((&id, &label), &tooltips, session, cx),
            move |d: &Self| d.fields.get(index).map(|field| &field.choice),
            move |d: &mut Self, id: String, cx| {
                if let Some(slot) = d.draft.get_mut(index) {
                    slot.clone_from(&id);
                }
                d.hover((!id.is_empty()).then_some(id), cx);
                d.refresh(cx);
            },
            cx,
        );
        NodeField {
            choice,
            tooltips,
            _subscription: subscription,
        }
    }

    fn loaded(&mut self, result: Result<Vec<CrucibleNode>, SessionError>, cx: &mut Context<Self>) {
        match result {
            Ok(nodes) => {
                for (slot, node) in self.draft.iter_mut().zip(&nodes) {
                    slot.clone_from(&node.selected);
                }
                self.nodes = nodes;
                self.refresh(cx);
            }
            Err(error) => self.load_error = Some(error.to_string()),
        }
    }

    /// Shows the choices and asks for the item with the chosen modifiers.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let revision = self.session.read(cx).build_revision();
        let item_id = self.item_id;
        for ((field, node), chosen) in self.fields.iter_mut().zip(&self.nodes).zip(&self.draft) {
            let tooltips = node
                .options
                .iter()
                .map(|option| Some((option.id.clone(), option.lines.clone())));
            field.tooltips.set_modifiers(
                std::iter::once(None).chain(tooltips),
                Arc::new(move |session, ids| session.crucible_mod_previews(item_id, ids)),
                revision,
            );
            let options = std::iter::once(("None".to_owned(), String::new()))
                .chain(
                    node.options
                        .iter()
                        .map(|option| (option.label.clone(), option.id.clone())),
                )
                .collect();
            field.choice.set(options, Some(chosen), self.saving, cx);
        }
        let (item_id, selections) = (self.item_id, self.draft.clone());
        let task = self.session.read(cx).query(
            move |session| session.crucible_preview(item_id, &selections),
            cx,
        );
        self.preview_task = Some(cx.spawn(async move |dialog, cx| {
            let target = task.await.ok().as_deref().map(PreviewTarget::text);
            let _ = dialog.update(cx, |dialog, cx| {
                let session = dialog.session.clone();
                show_preview(
                    &mut dialog.preview,
                    target.as_ref(),
                    &session,
                    |d: &mut Self| &mut d.preview,
                    cx,
                );
            });
        }));
        cx.notify();
    }

    /// Shows the item with modifier `mod_id` of a pointed node, or no card.
    fn hover(&mut self, mod_id: Option<String>, cx: &mut Context<Self>) {
        if self.hovered == mod_id {
            return;
        }
        self.hovered.clone_from(&mod_id);
        let Some(mod_id) = mod_id else {
            self.hover_task = None;
            let session = self.session.clone();
            show_preview(
                &mut self.hover_preview,
                None,
                &session,
                |d: &mut Self| &mut d.hover_preview,
                cx,
            );
            return;
        };
        let item_id = self.item_id;
        let task = self.session.read(cx).query(
            move |session| session.crucible_mod_previews(item_id, &[mod_id]),
            cx,
        );
        self.hover_task = Some(cx.spawn(async move |dialog, cx| {
            let target = task.await.ok().and_then(|previews| {
                let raw = previews.texts.into_iter().flatten().next()?;
                let mut target = PreviewTarget::text(&raw);
                target.slot = previews.slot;
                Some(target)
            });
            let _ = dialog.update(cx, |dialog, cx| {
                let session = dialog.session.clone();
                show_preview(
                    &mut dialog.hover_preview,
                    target.as_ref(),
                    &session,
                    |d: &mut Self| &mut d.hover_preview,
                    cx,
                );
            });
        }));
    }

    fn can_add(&self) -> bool {
        !self.nodes.is_empty() && !self.saving
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        if !self.can_add() {
            return;
        }
        let (item_id, crucible) = (self.item_id, self.draft.clone());
        let patch = ItemCraftPatch {
            crucible: Some(crucible),
            ..ItemCraftPatch::default()
        };
        let session = self.session.clone();
        apply_patch(self, &session, item_id, patch, cx);
    }
}

impl Render for CrucibleDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields =
            dialog_body().children(self.fields.iter().take(self.nodes.len()).enumerate().map(
                |(index, field)| {
                    let chosen = self.draft.get(index).cloned().unwrap_or_default();
                    let id = format!("crucible-node-row-{index}");
                    div()
                        .id(SharedString::from(id.clone()))
                        .debug_selector(move || id.clone())
                        .on_hover(cx.listener(move |d, hovered: &bool, _, cx| {
                            let shown = (*hovered && !chosen.is_empty()).then(|| chosen.clone());
                            d.hover(shown, cx);
                        }))
                        .child(control_row(
                            format!("Node {}", index + 1),
                            field.choice.tagged(cx),
                            cx,
                        ))
                },
            ));
        let card = self.preview.target().map(|target| {
            let manifest = super::super::display::game_manifest(&self.session, cx);
            div().child(
                ItemCardView::new(target.raw.clone(), self.preview.card().cloned())
                    .id("crucible-preview-card")
                    .manifest(manifest)
                    .diffs(self.preview.diffs())
                    .skills(self.preview.skills()),
            )
        });
        let dialog = cx.entity().downgrade();
        item_modal("crucible-dialog", "Add Crucible Modifier to Item", cx)
            .child(
                dialog_body()
                    .child(card_layout(
                        fields,
                        preview_card(&self.hover_preview, &self.session, cx),
                    ))
                    .children(card)
                    .children(dialog_error(self.load_error.as_deref())),
            )
            .footer(footer_button(
                "crucible-add",
                "Add",
                !self.can_add(),
                move |_, cx| {
                    let _ = dialog.update(cx, Self::add);
                },
            ))
            .footer(cancel_button("crucible-cancel", cx))
    }
}
