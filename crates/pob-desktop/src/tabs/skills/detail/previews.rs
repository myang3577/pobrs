//! Background loaders for gem tooltips, `PoE` 2 gem artwork, chosen gem levels, and stat-diff
//! previews in the Skills tab.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Pixels, Styled, Task, Window, anchored, canvas, deferred, div, point,
    prelude::FluentBuilder, px, rgb,
};
use pob_build::{GemPick, GemTooltip, PreviewStatDelta, SkillEditPreview};
use pob_core::Game;
use pob_session::gems::GemSocket;
use rubigo::Theme;

use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::gem_tooltip::{GemTooltipArt, load_gem_art};
use crate::widgets::keywords::TooltipLock;
use crate::widgets::stat_deltas::render_stat_diff_section;

/// Invisible full-size bounds probe canvas used to anchor hover tooltips.
pub(super) fn bounds_probe(slot: Rc<Cell<Bounds<Pixels>>>) -> AnyElement {
    canvas(move |bounds, _, _| slot.set(bounds), |_, (), _, _| {})
        .absolute()
        .inset_0()
        .into_any_element()
}

/// Renders a framed stat-diff hover tooltip anchored directly below `bounds`. When `locked`, it
/// occludes elements behind it so the pointer can enter it.
pub(super) fn render_anchored_diff_tooltip(
    bounds: Bounds<Pixels>,
    heading: &str,
    deltas: &[PreviewStatDelta],
    locked: bool,
    cx: &App,
) -> Option<AnyElement> {
    let diff = render_stat_diff_section(heading, deltas, Theme::get(cx))?;
    Some(
        deferred(
            anchored()
                .position(point(bounds.left(), bounds.bottom() + px(4.)))
                .snap_to_window_with_margin(px(8.))
                .child(
                    div()
                        .when(locked, InteractiveElement::occlude)
                        .min_w(px(210.))
                        .px(px(9.))
                        .py(px(6.))
                        .bg(rgb(0x0d_0f_14))
                        .border_1()
                        .border_color(colors::border())
                        .child(diff),
                ),
        )
        .with_priority(rubigo::layers::TOOLTIP)
        .into_any_element(),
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
    pub(super) tooltip: Result<GemTooltip, String>,
    pub(super) art: Option<GemTooltipArt>,
    pub(super) deltas: Vec<PreviewStatDelta>,
}

/// Loads the socketed gem tooltip and optional `PoE` 2 art for `(group_index, gem_index)`.
pub(super) fn query_socketed_tooltip(
    session: &SessionController,
    game: Game,
    socket: GemSocket,
    name_spec: String,
    skill_id: Option<String>,
    cx: &App,
) -> Task<LoadedGemTooltip> {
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

/// Loads tooltip, art, and stat diff preview for a candidate gem in the combobox dropdown.
#[expect(
    clippy::too_many_arguments,
    reason = "Choice preview query captures game, socket coordinates, candidate gem identifiers, and quality."
)]
pub(super) fn query_choice_preview(
    session: &SessionController,
    game: Game,
    group_index: usize,
    gem_index: usize,
    name: String,
    gem_id: String,
    skill_id: String,
    default_level: u32,
    default_quality: u32,
    cx: &App,
) -> Task<LoadedChoicePreview> {
    let task = session.query(
        move |session| {
            let level = session.chosen_gem_level(&gem_id).unwrap_or(default_level);
            let pick = GemPick {
                name: &name,
                gem_id: Some(&gem_id),
                skill_id: Some(&skill_id),
            };
            let tooltip = session
                .gem_tooltip(game, &pick, level, default_quality)
                .map_err(|e| e.to_string());
            let art = load_gem_art(session, game, &name, Some(&skill_id));
            let deltas = session
                .preview_skill_edit(SkillEditPreview::ChooseGem {
                    group_index,
                    gem_index,
                    gem_id: gem_id.clone(),
                })
                .unwrap_or_default();
            Ok(LoadedChoicePreview {
                tooltip,
                art,
                deltas,
            })
        },
        cx,
    );
    cx.background_spawn(async move {
        task.await.unwrap_or_else(|err| LoadedChoicePreview {
            tooltip: Err(err.to_string()),
            art: None,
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
struct LockedDiffTooltip {
    bounds: Bounds<Pixels>,
    heading: String,
    deltas: Vec<PreviewStatDelta>,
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

    pub(super) fn bounds_probe(&self) -> AnyElement {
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
            return render_anchored_diff_tooltip(
                locked.bounds,
                &locked.heading,
                &locked.deltas,
                true,
                cx,
            );
        }
        if self.lock.blocked_by_other(window, cx) {
            return None;
        }
        self.hovered
            .then(|| {
                render_anchored_diff_tooltip(self.bounds.get(), heading, &self.deltas, false, cx)
            })
            .flatten()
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
pub(super) type SharedGemCatalog = Arc<Vec<pob_build::GemOption>>;
