//! The Items view of the Compare tab (upstream `CompareTab:DrawItems`): the items of each slot of
//! both builds, the item and tree sets of each build, the tree jewels, and the copies of compared
//! items to the active build.

mod expanded;
mod previews;
mod rows;
mod sets;

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, IntoElement, Render, ScrollHandle,
    SharedString, Stateful, Subscription, Window, div, prelude::*, px, rgb,
};
use pob_build::ComparedItemPlace;
use pob_session::BuildView;
use pob_session::views::compare::items::{ItemRow, SlotDiff, equipment_rows, jewel_rows};
use pob_session::views::compare::primary_label;
use rubigo::{Checkbox, ScrollArea, ScrollAxes, Scrollbar, Theme};

use self::previews::EquipPreview;
use self::sets::SideSets;
use super::ComparedBuilds;
use super::bars::sets::SetKind;
use super::item_diffs::ItemDiffs;
use crate::session::SessionController;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::raster::SocketPreview;
use crate::widgets::colors;
use crate::widgets::input::focus_within::{BoundsCell, FocusTargets};

/// The color of the mark between the items of a row.
fn diff_color(diff: SlotDiff, cx: &App) -> Hsla {
    match diff {
        SlotDiff::Match => colors::ok(),
        SlotDiff::Missing => colors::danger(),
        SlotDiff::Extra => rgb(0x93_c5_fd).into(),
        SlotDiff::Different => rgb(0xf0_e6_8c).into(),
        SlotDiff::Empty => Theme::get(cx).colors.text_muted,
    }
}

/// Two columns of the same width: the active build left, the compared build right.
fn columns() -> Div {
    div().grid().grid_cols(2).gap(px(16.))
}

/// A heading of a part of the view (`h4`).
fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .my(px(18.6))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

/// The part of `place` in the selectors of the tests, for example `ring-1` or `socket-26196`.
fn place_key(place: &ComparedItemPlace) -> String {
    match place {
        ComparedItemPlace::Slot(slot) => slot.to_lowercase().replace([' ', '\''], "-"),
        ComparedItemPlace::Socket(node) => format!("socket-{node}"),
    }
}

/// What the pointer is over.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum HoverTarget {
    /// The name of an item: its row and whether it is the item of the active build.
    Item {
        place: ComparedItemPlace,
        primary: bool,
    },
    /// The `Equip` button of a row.
    Equip(ComparedItemPlace),
    /// The label of a jewel socket.
    Socket(u32),
}

impl HoverTarget {
    /// The debug selector of the element.
    fn selector(&self) -> String {
        match self {
            Self::Item { place, primary } => format!(
                "compare-item-{}-{}",
                place_key(place),
                if *primary { "primary" } else { "compared" }
            ),
            Self::Equip(place) => format!("compare-equip-{}", place_key(place)),
            Self::Socket(node) => format!("compare-socket-label-{node}"),
        }
    }
}

/// The view.
/// The user asks for a trade search of items like a compared item (upstream "Buy").
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuySimilarRequest {
    /// The item text.
    pub(crate) raw: String,
    /// The slot of the item, `None` for a jewel socket.
    pub(crate) slot: Option<String>,
}

pub(crate) struct CompareItems {
    model: Entity<ComparedBuilds>,
    passive_tree: Entity<TreeTab>,
    pub(in crate::tabs::compare) expanded: bool,
    sets: SideSets,
    hover: Option<(HoverTarget, BoundsCell)>,
    /// The elements whose focus counts as a hover. `Equip` holds its button, the tab stop.
    focus: FocusTargets<HoverTarget>,
    equip: EquipPreview,
    /// The stat changes on the card of the hovered item.
    item_diffs: ItemDiffs,
    socket_preview: SocketPreview,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl gpui::EventEmitter<BuySimilarRequest> for CompareItems {}

impl CompareItems {
    /// The view of the builds of `model`. `passive_tree` draws the tree around a jewel socket.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        passive_tree: Entity<TreeTab>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (sets, mut subscriptions) = SideSets::new(cx);
        let session = model.read(cx).session().clone();
        subscriptions.push(cx.observe(&model, |view, _, cx| view.sync(cx)));
        subscriptions.push(cx.observe(&session, |view, _, cx| view.sync(cx)));
        let mut view = Self {
            model,
            passive_tree,
            expanded: false,
            sets,
            hover: None,
            focus: FocusTargets::with_tab_stops(|target| !matches!(target, HoverTarget::Equip(_))),
            equip: EquipPreview::default(),
            item_diffs: ItemDiffs::default(),
            socket_preview: SocketPreview::default(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        view.sync(cx);
        view
    }

    fn session(&self, cx: &App) -> Entity<SessionController> {
        self.model.read(cx).session().clone()
    }

    /// The active build and the compared build, when both show.
    fn builds(&self, cx: &App) -> Option<(BuildView, BuildView)> {
        let primary = self.model.read(cx).session().read(cx).build()?.clone();
        Some((primary, self.model.read(cx).compared()?.clone()))
    }

    /// Shows the sets of the builds, and calculates the stat changes of `Equip` again for the
    /// changed builds.
    fn sync(&mut self, cx: &mut Context<Self>) {
        self.equip.clear();
        if let Some((HoverTarget::Equip(place), _)) = &self.hover {
            self.load_equip_preview(place.clone(), cx);
        }
        if let Some((primary, compared)) = self.builds(cx) {
            self.sets.sync(&primary, &compared, cx);
        }
        cx.notify();
    }

    fn set_expanded(&mut self, expanded: bool, cx: &mut Context<Self>) {
        self.expanded = expanded;
        self.hover = None;
        cx.notify();
    }

    /// Starts or ends the hover of `target`, whose bounds `anchor` measures.
    fn set_hover(
        &mut self,
        target: HoverTarget,
        hovered: bool,
        anchor: BoundsCell,
        cx: &mut Context<Self>,
    ) {
        if hovered {
            if let HoverTarget::Equip(place) = &target {
                self.load_equip_preview(place.clone(), cx);
            }
            self.hover = Some((target, anchor));
        } else if self.hover.as_ref().is_some_and(|(at, _)| *at == target) {
            self.hover = None;
        }
        cx.notify();
    }

    /// `child` in an element whose hover or focus shows the preview of `target`, with the
    /// selector of `target` as its id.
    fn hover_area(
        &self,
        target: HoverTarget,
        child: impl IntoElement,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let key = target.selector();
        let area = div()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key)
            .child(child);
        let (area, anchor) = self.focus.track(&target, area, cx);
        area.on_hover(cx.listener(move |view, hovered: &bool, _, cx| {
            view.set_hover(target.clone(), *hovered, Rc::clone(&anchor), cx);
        }))
    }

    /// The focus handle of the element with the debug selector `selector`.
    #[cfg(test)]
    pub(in crate::tabs::compare) fn focus_handle(
        &self,
        selector: &str,
    ) -> Option<gpui::FocusHandle> {
        self.focus.handle(|target| target.selector() == selector)
    }

    /// Keeps a focus target for each element of `rows` with a preview.
    fn sync_focus(&mut self, rows: &[&ItemRow], window: &mut Window, cx: &mut Context<Self>) {
        let keys = rows.iter().flat_map(|row| {
            let place = &row.place;
            let item = |primary: bool| HoverTarget::Item {
                place: place.clone(),
                primary,
            };
            let compared = row.compared.is_some();
            [
                row.primary.is_some().then(|| item(true)),
                compared.then(|| item(false)),
                (compared && !row.slot_missing).then(|| HoverTarget::Equip(place.clone())),
                match place {
                    ComparedItemPlace::Socket(node) => Some(HoverTarget::Socket(*node)),
                    ComparedItemPlace::Slot(_) => None,
                },
            ]
            .into_iter()
            .flatten()
        });
        self.focus
            .sync(keys, window, cx, |view, target, focused, anchor, cx| {
                view.set_hover(target.clone(), focused, Rc::clone(anchor), cx);
            });
    }

    /// Copies the compared item of `place` to the active build. `equip` also equips it.
    fn copy(&self, place: ComparedItemPlace, equip: bool, cx: &mut Context<Self>) {
        let Some(index) = self.model.read(cx).active() else {
            return;
        };
        self.session(cx).update(cx, |session, cx| {
            session.run_edit(
                move |session| session.copy_compared_item(index, &place, equip),
                cx,
            );
        });
    }

    fn render_heads(primary: &BuildView, compared: Option<&str>) -> Div {
        let head = |text: String| {
            div()
                .my(px(16.4))
                .text_size(px(16.4))
                .font_weight(FontWeight::BOLD)
                .child(text)
        };
        columns()
            .child(head(primary_label(primary)).text_color(colors::compare_added()))
            .child(head(compared.unwrap_or_default().to_owned()))
    }

    fn render_rows(
        &self,
        rows: &[ItemRow],
        label: &'static str,
        builds: (&BuildView, &BuildView),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = div()
            .flex()
            .flex_col()
            .debug_selector(move || format!("compare-items-{}", label.to_lowercase()));
        list.children(rows.iter().map(|row| {
            if self.expanded {
                self.render_block(row, builds, window, cx)
            } else {
                self.render_row(row, builds, window, cx)
            }
        }))
        .into_any_element()
    }

    fn render_body(
        &mut self,
        primary: &BuildView,
        compared: &BuildView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let builds = (primary, compared);
        let equipment = equipment_rows(primary, compared);
        let jewels = jewel_rows(primary, compared);
        let rows: Vec<&ItemRow> = equipment.iter().chain(&jewels).collect();
        self.sync_focus(&rows, window, cx);
        let label = self.model.read(cx).active_label().map(str::to_owned);
        let equipment_list = self.render_rows(&equipment, "Equipment", builds, window, cx);
        let jewel_list = self.render_rows(&jewels, "Jewels", builds, window, cx);
        let previews = self.render_previews(primary, (&equipment, &jewels), window, cx);
        div()
            .flex()
            .flex_col()
            .child(
                div().flex().child(
                    div()
                        .debug_selector(|| "compare-items-expanded".to_owned())
                        .child(
                            Checkbox::new("compare-items-expanded", "Expanded mode", self.expanded)
                                .label_before()
                                .on_change(cx.listener(|view, checked: &bool, _, cx| {
                                    view.set_expanded(*checked, cx);
                                })),
                        ),
                ),
            )
            .child(Self::render_heads(primary, label.as_deref()))
            .child(self.sets.render_row(SetKind::Item, cx))
            .child(equipment_list)
            .child(self.sets.render_row(SetKind::Tree, cx))
            .when(!jewels.is_empty(), |body| {
                body.child(heading("-- Jewels --")).child(jewel_list)
            })
            .children(previews)
    }
}

impl Render for CompareItems {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((primary, compared)) = self.builds(cx) else {
            return div().into_any_element();
        };
        let body = self.render_body(&primary, &compared, window, cx);
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .scroll_area("compare-items", ScrollAxes::Vertical, &self.scroll)
                    .size_full()
                    .child(body),
            )
            .child(
                Scrollbar::vertical("compare-items-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
            .into_any_element()
    }
}
