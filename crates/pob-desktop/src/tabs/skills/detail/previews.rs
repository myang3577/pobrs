//! Background loaders for gem tooltips, `PoE` 2 gem artwork, chosen gem levels, and stat-diff
//! previews in the Skills tab.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Anchor, AnyElement, App, AppContext, Bounds, Context, Div, Entity, IntoElement, ParentElement,
    Pixels, Point, Stateful, Styled, Task, Window, anchored, deferred, div, point, px, rgb,
};
use pob_build::{GemOption, GemPick, GemTooltip, PreviewStatDelta, SkillEditPreview};
use pob_session::gems::GemSocket;
use rubigo::Theme;

use super::preview_trigger::PreviewTrigger;
use crate::session::SessionController;
use crate::widgets::gem_tooltip::{GemTooltipArt, load_gem_art};
use crate::widgets::keywords::{TooltipCard, TooltipLock};
use crate::widgets::stat_deltas::render_stat_diff_section;
use crate::widgets::{breakdown, colors};

/// The width of a gem card and its margin.
const CARD_ROOM_PX: f32 = 356.0;

/// An element over its parent that stores the window bounds of the parent in `slot`, to anchor
/// a hover tooltip.
pub(in crate::tabs::skills) fn bounds_probe(slot: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    breakdown::bounds_probe(move |bounds, _| slot.set(bounds))
}

/// The tooltip `card` at `position`, kept inside the window.
pub(super) fn tooltip_at(position: Point<Pixels>, card: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .position(position)
            .snap_to_window_with_margin(px(8.))
            .child(card),
    )
    .with_priority(rubigo::layers::TOOLTIP)
    .into_any_element()
}

/// The tooltip `card` at the side of `bounds` that has the width for it, so it does not cover them.
pub(super) fn tooltip_at_side(
    bounds: Bounds<Pixels>,
    window: &Window,
    card: impl IntoElement,
) -> AnyElement {
    let right = beside(bounds);
    let (anchor, position) = if right.x + px(CARD_ROOM_PX) <= window.viewport_size().width {
        (Anchor::TopLeft, right)
    } else {
        (
            Anchor::TopRight,
            point(bounds.left() - px(8.), bounds.top()),
        )
    };
    deferred(
        anchored()
            .anchor(anchor)
            .position(position)
            .snap_to_window_with_margin(px(8.))
            .child(card),
    )
    .with_priority(rubigo::layers::TOOLTIP)
    .into_any_element()
}

/// The position of a tooltip below `bounds`.
pub(super) fn below(bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(bounds.left(), bounds.bottom() + px(4.))
}

/// The position of a tooltip at the right of `bounds`.
pub(super) fn beside(bounds: Bounds<Pixels>) -> Point<Pixels> {
    point(bounds.right() + px(8.), bounds.top())
}

/// The tooltip that Alt holds in place, else the tooltip `live`. `card` gives the position and the
/// card of a tooltip.
pub(in crate::tabs::skills) fn lockable_tooltip<T: TooltipCard>(
    lock: &mut TooltipLock<T>,
    live: Option<T>,
    window: &Window,
    cx: &App,
    card: impl Fn(&T, &App) -> Option<(Point<Pixels>, Div)>,
) -> Option<AnyElement> {
    lock.sync(window, cx, || live.clone());
    if let Some(locked) = lock.locked() {
        let (position, card) = card(locked, cx)?;
        return Some(tooltip_at(position, lock.frame(card)));
    }
    if lock.blocked_by_other(window, cx) {
        return None;
    }
    let (position, card) = card(&live?, cx)?;
    Some(tooltip_at(position, card))
}

/// The card of a stat-diff tooltip. `None` without a changed stat.
fn diff_card(heading: &str, deltas: &[PreviewStatDelta], cx: &App) -> Option<Div> {
    let diff = render_stat_diff_section(heading, deltas, Theme::get(cx))?;
    Some(
        div()
            .min_w(px(210.))
            .px(px(9.))
            .py(px(6.))
            .bg(rgb(0x0d_0f_14))
            .border_1()
            .border_color(colors::border())
            .child(diff),
    )
}

/// Combined result of loading a gem tooltip and optional `PoE` 2 artwork banner.
#[derive(Clone)]
pub(super) struct LoadedGemTooltip {
    pub(super) tooltip: Result<GemTooltip, String>,
    pub(super) art: Option<GemTooltipArt>,
}

/// Combined result of loading a gem choice preview in the open gem dropdown.
#[derive(Clone)]
pub(super) struct LoadedChoicePreview {
    pub(super) gem: LoadedGemTooltip,
    pub(super) deltas: Vec<PreviewStatDelta>,
}

/// Loads the socketed gem tooltip and optional `PoE` 2 art for `socket`.
pub(super) fn query_socketed_tooltip(
    session: &SessionController,
    socket: GemSocket,
    name_spec: String,
    skill_id: Option<String>,
    cx: &App,
) -> Task<LoadedGemTooltip> {
    let game = session.active_game();
    let task = session.query(
        move |session| {
            let tooltip = session
                .socketed_gem_tooltip(socket)
                .map_err(|e| e.to_string());
            let art = load_gem_art(session, game, &name_spec, skill_id.as_deref());
            Ok(LoadedGemTooltip { tooltip, art })
        },
        cx,
    );
    cx.background_spawn(async move {
        task.await.unwrap_or_else(|err| LoadedGemTooltip {
            tooltip: Err(err.to_string()),
            art: None,
        })
    })
}

/// Loads tooltip, art, and stat diff preview for the candidate `gem` of `socket` in the combobox
/// dropdown, at the default quality of the build.
pub(super) fn query_choice_preview(
    session: &SessionController,
    socket: GemSocket,
    gem: GemOption,
    cx: &App,
) -> Task<LoadedChoicePreview> {
    let game = session.active_game();
    let default_quality = session
        .build()
        .map_or(0, |build| build.gem_options.default_gem_quality);
    let task = session.query(
        move |session| {
            let level = session
                .chosen_gem_level(&gem.gem_id)
                .unwrap_or(gem.default_level);
            let pick = GemPick {
                name: &gem.name,
                gem_id: Some(&gem.gem_id),
                skill_id: Some(&gem.skill_id),
            };
            let tooltip = session
                .gem_tooltip(game, &pick, level, default_quality)
                .map_err(|e| e.to_string());
            let art = load_gem_art(session, game, &gem.name, Some(&gem.skill_id));
            let deltas = session
                .preview_skill_edit(SkillEditPreview::ChooseGem {
                    group_index: socket.group_index,
                    gem_index: socket.gem_index,
                    gem_id: gem.gem_id.clone(),
                })
                .unwrap_or_default();
            Ok(LoadedChoicePreview {
                gem: LoadedGemTooltip { tooltip, art },
                deltas,
            })
        },
        cx,
    );
    cx.background_spawn(async move {
        task.await.unwrap_or_else(|err| LoadedChoicePreview {
            gem: LoadedGemTooltip {
                tooltip: Err(err.to_string()),
                art: None,
            },
            deltas: Vec::new(),
        })
    })
}

/// Loads a [`SkillEditPreview`] stat delta list on the background executor.
pub(super) fn query_skill_edit_preview(
    session: &SessionController,
    edit: SkillEditPreview,
    cx: &App,
) -> Task<Vec<PreviewStatDelta>> {
    let task = session.query(move |session| session.preview_skill_edit(edit), cx);
    cx.background_spawn(async move { task.await.unwrap_or_default() })
}

/// Frozen stat-diff hover tooltip payload and anchor while Alt locks it in place.
#[derive(Clone)]
struct LockedDiffTooltip {
    bounds: Bounds<Pixels>,
    heading: String,
    deltas: Vec<PreviewStatDelta>,
}

impl TooltipCard for LockedDiffTooltip {
    fn id(&self) -> String {
        format!("diff-{}-{:?}", self.heading, self.bounds)
    }

    fn card(&self, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        diff_card(&self.heading, &self.deltas, cx).map(IntoElement::into_any_element)
    }
}

/// The stat-diff preview of the toggle of the view `T`, which shows on hover and on focus.
pub(super) struct TogglePreview<T> {
    pub(super) trigger: PreviewTrigger<T>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    deltas: Vec<PreviewStatDelta>,
    task: Option<Task<()>>,
    lock: TooltipLock<LockedDiffTooltip>,
}

impl<T: 'static> TogglePreview<T> {
    pub(super) fn new(trigger: PreviewTrigger<T>) -> Self {
        Self {
            trigger,
            bounds: Rc::default(),
            deltas: Vec::new(),
            task: None,
            lock: TooltipLock::default(),
        }
    }

    pub(super) fn clear_cached(&mut self) {
        self.deltas.clear();
        self.task = None;
        self.lock.clear();
    }

    /// `cell` with the toggle in it as the cell of the preview, with the tooltip while it shows.
    pub(super) fn wrap(
        &mut self,
        cell: Stateful<Div>,
        heading: &str,
        window: &Window,
        cx: &Context<T>,
    ) -> Stateful<Div> {
        let shows = self.trigger.shows() && !self.deltas.is_empty();
        let live = shows.then(|| LockedDiffTooltip {
            bounds: self.bounds.get(),
            heading: heading.to_owned(),
            deltas: self.deltas.clone(),
        });
        let tooltip = lockable_tooltip(&mut self.lock, live, window, cx, |tip, cx| {
            Some((below(tip.bounds), diff_card(&tip.heading, &tip.deltas, cx)?))
        });
        self.trigger
            .track(cell, cx)
            .relative()
            .child(bounds_probe(Rc::clone(&self.bounds)))
            .children(tooltip)
    }

    /// Loads the deltas of `edit` when the preview `field` of `this` shows. Without an edit, the
    /// preview has no deltas.
    pub(super) fn load(
        this: &mut T,
        shows: bool,
        edit: Option<SkillEditPreview>,
        session: Entity<SessionController>,
        field: fn(&mut T) -> &mut Self,
        cx: &mut Context<T>,
    ) {
        cx.notify();
        let state = field(this);
        state.task = None;
        if !shows {
            return;
        }
        let Some(edit) = edit else {
            state.deltas.clear();
            return;
        };
        let revision = session.read(cx).build_revision();
        let task = query_skill_edit_preview(session.read(cx), edit, cx);
        state.task = Some(cx.spawn(async move |weak, cx| {
            let deltas = task.await;
            let _ = weak.update(cx, |view, cx| {
                if session.read(cx).build_revision() == revision {
                    field(view).deltas = deltas;
                    cx.notify();
                }
            });
        }));
    }
}

/// Wrapper keeping an `Arc<Vec<GemOption>>` cache cheaply cloneable across gem rows.
pub(super) type SharedGemCatalog = Arc<Vec<GemOption>>;
