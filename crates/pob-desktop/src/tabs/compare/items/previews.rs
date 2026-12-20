//! The hover previews of the Items view, next to what the pointer is over, as upstream draws
//! them: the stat changes of `Equip` left of the button, the tree above a jewel socket label, and
//! the card of an item beside its name.

use gpui::{AnyElement, App, Context, Div, Task, Window, div, prelude::*, px};
use pob_build::{ComparedItem, ComparedItemPlace, ItemDiffPreview};
use pob_session::BuildView;
use pob_session::views::compare::items::ItemRow;
use rubigo::Theme;

use super::{CompareItems, HoverTarget};
use crate::assets::item_art::card_manifests;
use crate::tabs::compare::item_diffs::{DiffBuild, ItemDiffsRequest};
use crate::widgets::form::error_banner;
use crate::widgets::item_card::{ItemCardView, Placement, floating_at};
use crate::widgets::stat_deltas::render_stat_deltas;

/// The stat changes of `Equip` of the hovered row: its place, and the changes or the error once
/// they are calculated.
#[derive(Default)]
pub(super) struct EquipPreview {
    place: Option<ComparedItemPlace>,
    result: Option<Result<ItemDiffPreview, String>>,
    task: Option<Task<()>>,
}

impl EquipPreview {
    /// Drops the changes, which belong to builds that changed.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

impl CompareItems {
    /// Calculates the stat changes of `Equip` of the compared item at `place`, unless they are
    /// calculated or are being calculated.
    pub(super) fn load_equip_preview(&mut self, place: ComparedItemPlace, cx: &mut Context<Self>) {
        if self.equip.place.as_ref() == Some(&place) {
            return;
        }
        let Some(index) = self.model.read(cx).active() else {
            return;
        };
        self.equip = EquipPreview {
            place: Some(place.clone()),
            ..EquipPreview::default()
        };
        let asked = place.clone();
        let work = self.session(cx).read(cx).query(
            move |session| session.preview_compared_item(index, &asked),
            cx,
        );
        self.equip.task = Some(cx.spawn(async move |view, cx| {
            let result = work.await.map_err(|err| err.to_string());
            let _ = view.update(cx, |view, cx| {
                if view.equip.place.as_ref() == Some(&place) {
                    view.equip.result = Some(result);
                    view.equip.task = None;
                    cx.notify();
                }
            });
        }));
    }

    /// The stat changes of `Equip` of `row`, as upstream's tooltip of the button.
    fn equip_preview(&self, row: &ItemRow, cx: &App) -> Div {
        let theme = Theme::get(cx);
        let muted = |text: String| div().text_color(theme.colors.text_muted).child(text);
        let result = self.equip.result.as_ref();
        let deltas = match result {
            Some(Ok(preview)) => preview.deltas.as_slice(),
            _ => &[],
        };
        div()
            .max_w(px(448.))
            .px(px(9.6))
            .py(px(6.4))
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .debug_selector(|| "compare-equip-preview".to_owned())
            .child(format!(
                "Equipping this item in {} will give you:",
                row.label
            ))
            .children(
                row.primary
                    .as_ref()
                    .map(|replaced| muted(format!("(replacing {})", replaced.title))),
            )
            .children(match result {
                Some(Err(error)) => Some(error_banner(error.clone())),
                _ => None,
            })
            .children(result.is_none().then(|| {
                muted("Calculating…".to_owned())
                    .debug_selector(|| "compare-equip-calculating".to_owned())
            }))
            .children(
                matches!(result, Some(Ok(_)))
                    .then_some(deltas.is_empty())
                    .filter(|empty| *empty)
                    .map(|_| div().child("No changes.")),
            )
            .children(render_stat_deltas(deltas))
    }

    /// The card of an item of either build, with its stat changes in the build that has it. An
    /// item of the active build shows its computed card; a compared item shows the card of its
    /// text, as its ID belongs to the other build.
    fn item_preview(
        &mut self,
        row: &ItemRow,
        primary: bool,
        build: &BuildView,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let side = if primary { &row.primary } else { &row.compared }.as_ref()?;
        let card = primary
            .then(|| build.item_cards.get(&side.id).cloned())
            .flatten();
        let (session, request, manifest, art) = {
            let model = self.model.read(cx);
            let session = model.session().clone();
            let item_build = if primary { build } else { model.compared()? };
            let item = item_build
                .all_items
                .iter()
                .find(|item| item.id == side.id)?;
            let (manifest, art) = card_manifests(
                session.read(cx).build_session(),
                item_build.game,
                item.into(),
            );
            let (build, revision) = if primary {
                (DiffBuild::Active, session.read(cx).build_revision())
            } else {
                (DiffBuild::Compared(model.active()?), model.revision())
            };
            let item = ComparedItem::Id(side.id);
            (
                session,
                ItemDiffsRequest {
                    build,
                    item,
                    revision,
                },
                manifest,
                art,
            )
        };
        self.item_diffs.load(
            &request,
            &session,
            |view: &mut Self| &mut view.item_diffs,
            cx,
        );
        Some(
            div()
                .flex_none()
                .debug_selector(|| "compare-item-preview".to_owned())
                .child(
                    ItemCardView::new(side.raw.clone(), card)
                        .id("compare-item-card")
                        .manifest(manifest)
                        .item_art(art)
                        .diffs(self.item_diffs.sections(&request)),
                ),
        )
    }

    /// The preview of what the pointer is over, floating next to it.
    pub(super) fn render_previews(
        &mut self,
        primary: &BuildView,
        (equipment, jewels): (&[ItemRow], &[ItemRow]),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (target, anchor) = self.hover.clone()?;
        let row_at = |place: &ComparedItemPlace| {
            equipment
                .iter()
                .chain(jewels)
                .find(|row| row.place == *place)
        };
        let (content, placement) = match &target {
            HoverTarget::Equip(place) => (self.equip_preview(row_at(place)?, cx), Placement::Left),
            HoverTarget::Item {
                place,
                primary: own,
            } => (
                self.item_preview(row_at(place)?, *own, primary, cx)?,
                Placement::Beside,
            ),
            HoverTarget::Socket(node) => {
                let revision = self.model.read(cx).session().read(cx).build_revision();
                let tree = self.passive_tree.clone();
                let image =
                    self.socket_preview
                        .image(&tree, *node, revision, cx, |view: &mut Self| {
                            &mut view.socket_preview
                        })?;
                let preview = div()
                    .debug_selector(|| "compare-socket-preview".to_owned())
                    .child(image);
                (preview, Placement::Above)
            }
        };
        Some(floating_at(anchor.get(), placement, content, window))
    }
}
