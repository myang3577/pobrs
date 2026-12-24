//! Background loaders for gem tooltips, `PoE` 2 gem artwork, chosen gem levels, and stat-diff
//! previews in the Skills tab.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Div, Entity, IntoElement, ParentElement, Pixels,
    Point, Styled, Task, Window, anchored, deferred, div, point, px, rgb,
};
use pob_build::{GemOption, GemPick, GemTooltip, PreviewStatDelta, SkillEditPreview};
use pob_session::gems::GemSocket;
use rubigo::Theme;

use crate::session::SessionController;
use crate::widgets::gem_tooltip::{GemTooltipArt, load_gem_art};
use crate::widgets::keywords::{TooltipCard, TooltipLock};
use crate::widgets::stat_deltas::render_stat_diff_section;
use crate::widgets::{breakdown, colors};

/// An element over its parent that stores the window bounds of the parent in `slot`, to anchor
/// a hover tooltip.
pub(in crate::tabs::skills) fn bounds_probe(slot: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    breakdown::bounds_probe(move |bounds, _| slot.set(bounds))
}

/// The tooltip `card` at `position`, kept inside the window.
pub(in crate::tabs::skills) fn tooltip_at(
    position: Point<Pixels>,
    card: impl IntoElement,
) -> AnyElement {
    deferred(
        anchored()
            .position(position)
            .snap_to_window_with_margin(px(8.))
            .child(card),
    )
    .with_priority(rubigo::layers::TOOLTIP)
    .into_any_element()
}

/// The tooltip `card` below `bounds`, kept inside the window.
pub(super) fn tooltip_below(bounds: Bounds<Pixels>, card: impl IntoElement) -> AnyElement {
    tooltip_at(point(bounds.left(), bounds.bottom() + px(4.)), card)
}

/// The tooltip `card` at the right of `bounds`, kept inside the window.
pub(super) fn tooltip_beside(bounds: Bounds<Pixels>, card: impl IntoElement) -> AnyElement {
    tooltip_at(point(bounds.right() + px(8.), bounds.top()), card)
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

/// Starts a diff preview task if `should_query`, returning the current build revision alongside
/// the background task.
pub(super) fn start_diff_preview(
    session: &SessionController,
    should_query: bool,
    edit: SkillEditPreview,
    cx: &App,
) -> Option<(u64, Task<Vec<PreviewStatDelta>>)> {
    if !should_query {
        return None;
    }
    let revision = session.build_revision();
    Some((revision, query_skill_edit_preview(session, edit, cx)))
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

/// Hover state and cached stat-diff preview for an enabled toggle checkbox.
pub(super) struct HoverDiffState {
    pub(super) hovered: bool,
    pub(super) bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) deltas: Vec<PreviewStatDelta>,
    pub(super) task: Option<Task<()>>,
    lock: TooltipLock<LockedDiffTooltip>,
}

impl Default for HoverDiffState {
    fn default() -> Self {
        Self {
            hovered: false,
            bounds: Rc::new(Cell::new(Bounds::default())),
            deltas: Vec::new(),
            task: None,
            lock: TooltipLock::default(),
        }
    }
}

impl HoverDiffState {
    pub(super) fn clear_cached(&mut self) {
        self.deltas.clear();
        self.task = None;
        self.lock.clear();
    }

    pub(super) fn bounds_probe(&self) -> impl IntoElement {
        bounds_probe(Rc::clone(&self.bounds))
    }

    pub(super) fn render_tooltip(
        &mut self,
        heading: &str,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let hovered = self.hovered;
        let bounds = self.bounds.get();
        let deltas = &self.deltas;
        let sync = self.lock.sync(window, cx, || {
            (hovered && !deltas.is_empty()).then(|| LockedDiffTooltip {
                bounds,
                heading: heading.to_owned(),
                deltas: deltas.clone(),
            })
        });
        if sync.locked
            && let Some(locked) = self.lock.locked()
        {
            let card = diff_card(&locked.heading, &locked.deltas, cx)?;
            return Some(tooltip_below(locked.bounds, self.lock.frame(card)));
        }
        if self.lock.blocked_by_other(window, cx) {
            return None;
        }
        self.hovered
            .then(|| diff_card(heading, &self.deltas, cx))
            .flatten()
            .map(|card| tooltip_below(self.bounds.get(), card))
    }

    pub(super) fn set_hovered<T: 'static>(
        this: &mut T,
        hovered: bool,
        should_query: bool,
        edit: SkillEditPreview,
        field: fn(&mut T) -> &mut Self,
        entity_session: fn(&T) -> &Entity<SessionController>,
        cx: &mut Context<T>,
    ) {
        field(this).hovered = hovered;
        if !hovered {
            field(this).task = None;
            cx.notify();
            return;
        }
        let session_ref = entity_session(this).read(cx);
        let Some((revision, task)) = start_diff_preview(session_ref, should_query, edit, cx) else {
            field(this).deltas.clear();
            field(this).task = None;
            cx.notify();
            return;
        };
        field(this).task = Some(cx.spawn(async move |weak, cx| {
            let deltas = task.await;
            let _ = weak.update(cx, |view, cx| {
                if entity_session(view).read(cx).build_revision() == revision {
                    field(view).deltas = deltas;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}

/// Wrapper keeping an `Arc<Vec<GemOption>>` cache cheaply cloneable across gem rows.
pub(super) type SharedGemCatalog = Arc<Vec<GemOption>>;
