//! Calcs sections popped out of the page into floating overlays (`CalcSectionControl:234-435`,
//! `Build.lua:1388-1404`). They stay over every tab, move by their bar, and close with the button
//! of the bar. A build load closes them; an edit calculates them again.

use std::collections::HashSet;

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Render, Role, Subscription, Task, WeakEntity, Window, canvas,
    deferred, div, point, prelude::*, px,
};
use pob_build::{CalcSectionView, CalcsSkillTarget};
use pob_format::search::SearchQuery;
use pob_session::settings::view_state::ViewStateChange;
use rubigo::{IconName, Theme, layers};

use super::JumpToNode;
use super::card::{CardCells, CardContext, CollapseOverrides, header_button, render_section_card};
use super::cells::CellFocus;
use super::inspection::{CalcsSource, InspectQuery};
use super::popup::JumpToPassiveNode;
use crate::session::SessionController;
use crate::widgets::breakdown::art::BreakdownArt;

const BAR_HEIGHT: f32 = 28.0;
/// Width of an overlay with rows of a label and a value.
const CARD_WIDTH: f32 = 300.0;
/// Width of an overlay with a table.
const TABLE_WIDTH: f32 = 720.0;
/// Height of the bar that must stay in the window.
const KEEP_VISIBLE: f32 = 24.0;

/// The width of the overlay of `section`.
const fn overlay_width(section: &CalcSectionView) -> Pixels {
    px(if section.width > 1 {
        TABLE_WIDTH
    } else {
        CARD_WIDTH
    })
}

/// A popped-out section. The id is kept apart from the view, so that a listener of the view can
/// close or raise it while the view updates.
struct OverlayEntry {
    id: String,
    view: Entity<CalcSectionOverlay>,
}

/// The popped-out sections and the collapse overrides that the page shares with them.
pub struct CalcsOverlays {
    session: Entity<SessionController>,
    entries: Vec<OverlayEntry>,
    target: CalcsSkillTarget,
    collapse: CollapseOverrides,
    generation: u64,
    revision: u64,
    refresh: Option<Task<()>>,
    _session: Subscription,
}

impl EventEmitter<JumpToNode> for CalcsOverlays {}

impl CalcsOverlays {
    /// Creates the overlays of the build of `session`.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let (generation, revision) = {
            let session = session.read(cx);
            (session.build_generation(), session.build_revision())
        };
        let observe = cx.observe(&session, |this, _, cx| this.sync_session(cx));
        Self {
            session,
            entries: Vec::new(),
            target: CalcsSkillTarget::default(),
            collapse: CollapseOverrides::new(),
            generation,
            revision,
            refresh: None,
            _session: observe,
        }
    }

    pub(super) const fn collapse(&self) -> &CollapseOverrides {
        &self.collapse
    }

    /// Ids of the popped-out sections.
    pub(super) fn popped_out(&self) -> HashSet<String> {
        self.entries.iter().map(|entry| entry.id.clone()).collect()
    }

    /// Number of open overlays.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no overlay is open.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The section that the overlay of `id` shows, if it is open.
    #[must_use]
    pub fn section(&self, id: &str, cx: &App) -> Option<CalcSectionView> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.view.read(cx).section.clone())
    }

    /// Collapses or expands a sub-section on the page and in the overlays, and keeps it in the
    /// build.
    pub(super) fn set_collapsed(
        &mut self,
        section: &str,
        subsection: &str,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) {
        self.collapse
            .insert((section.to_owned(), subsection.to_owned()), collapsed);
        let change = ViewStateChange::CalcsSection {
            id: section.to_owned(),
            subsection: subsection.to_owned(),
            collapsed,
        };
        self.session
            .update(cx, |session, cx| session.set_view_state(change, cx));
        for entry in &self.entries {
            entry.view.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    /// Pops `section` out at the window bounds of its card, kept in the window.
    pub(super) fn open(
        &mut self,
        section: CalcSectionView,
        card: Bounds<Pixels>,
        target: CalcsSkillTarget,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.target = target;
        let width = overlay_width(&section);
        let viewport = window.viewport_size();
        let origin = point(
            card.origin.x.min(viewport.width - width).max(px(0.)),
            card.origin
                .y
                .min(viewport.height - px(KEEP_VISIBLE))
                .max(px(0.)),
        );
        self.close(&section.id, cx);
        let owner = cx.entity().downgrade();
        let query = self.query(cx);
        let art = BreakdownArt::of_game(
            self.session.read(cx).build_session(),
            self.session.read(cx).active_game(),
        );
        let session = self.session.clone();
        let id = section.id.clone();
        let view = cx.new(|cx| {
            let mut overlay = CalcSectionOverlay::new(owner, session, section, origin, cx);
            overlay.focus.set_art(art, cx);
            overlay
                .focus
                .set_query(query, cx, |overlay| &mut overlay.focus);
            overlay
        });
        self.entries.push(OverlayEntry { id, view });
        cx.notify();
    }

    /// Keeps the overlays on the sections and the target of the tab.
    pub(super) fn sync(
        &mut self,
        sections: &[CalcSectionView],
        target: CalcsSkillTarget,
        cx: &mut Context<Self>,
    ) {
        if self.target != target {
            self.target = target;
            // The tab inspects the new target and gives its sections here.
            self.refresh = None;
            self.update_queries(cx);
        }
        self.apply_sections(sections, cx);
    }

    fn query(&self, cx: &App) -> Option<InspectQuery> {
        let session = self.session.read(cx);
        session
            .build()
            .filter(|build| build.evaluated)
            .map(|_| InspectQuery {
                source: CalcsSource::Active,
                target: self.target.clone(),
                revision: session.build_revision(),
            })
    }

    fn update_queries(&self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        for entry in &self.entries {
            entry.view.update(cx, |overlay, cx| {
                overlay
                    .focus
                    .set_query(query.clone(), cx, |overlay| &mut overlay.focus);
            });
        }
    }

    fn apply_sections(&self, sections: &[CalcSectionView], cx: &mut Context<Self>) {
        for entry in &self.entries {
            entry.view.update(cx, |overlay, cx| {
                if let Some(section) = sections.iter().find(|s| s.id == overlay.section.id)
                    && *section != overlay.section
                {
                    overlay.section = section.clone();
                    cx.notify();
                }
            });
        }
    }

    fn close(&mut self, id: &str, cx: &mut Context<Self>) {
        self.entries.retain(|entry| entry.id != id);
        cx.notify();
    }

    fn raise(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return;
        };
        if index + 1 < self.entries.len() {
            let entry = self.entries.remove(index);
            self.entries.push(entry);
            cx.notify();
        }
    }

    fn sync_session(&mut self, cx: &mut Context<Self>) {
        let (generation, revision, evaluated) = {
            let session = self.session.read(cx);
            (
                session.build_generation(),
                session.build_revision(),
                session.build().is_some_and(|build| build.evaluated),
            )
        };
        if generation != self.generation {
            self.generation = generation;
            self.entries.clear();
            self.collapse.clear();
            self.refresh = None;
            cx.notify();
        }
        if revision == self.revision {
            return;
        }
        self.revision = revision;
        self.update_queries(cx);
        if self.entries.is_empty() || !evaluated {
            return;
        }
        let target = self.target.clone();
        let query = target.clone();
        let fetch = self
            .session
            .read(cx)
            .query(move |session| session.inspect_calcs(&query, None), cx);
        self.refresh = Some(cx.spawn(async move |this, cx| {
            // A failed refresh keeps the last sections.
            if let Ok(view) = fetch.await {
                let _ = this.update(cx, |this, cx| {
                    if this.target == target && this.revision == revision {
                        this.apply_sections(&view.sections, cx);
                    }
                });
            }
        }));
    }
}

impl Render for CalcsOverlays {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.entries.iter().enumerate().map(|(index, entry)| {
            deferred(entry.view.clone())
                .with_priority(layers::FLOATING_PANEL + index.min(layers::LAYER_SIZE - 1))
        }))
    }
}

/// One popped-out section with its own cell breakdowns.
pub(super) struct CalcSectionOverlay {
    owner: WeakEntity<CalcsOverlays>,
    section: CalcSectionView,
    origin: Point<Pixels>,
    drag: Option<Point<Pixels>>,
    pub(super) focus: CellFocus,
    _jump: Subscription,
}

impl CalcSectionOverlay {
    fn new(
        owner: WeakEntity<CalcsOverlays>,
        session: Entity<SessionController>,
        section: CalcSectionView,
        origin: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = CellFocus::new(session, cx, |overlay| &mut overlay.focus);
        let jump = cx.subscribe(
            focus.popup(),
            |overlay, _, event: &JumpToPassiveNode, cx| {
                let _ = overlay
                    .owner
                    .update(cx, |_, cx| cx.emit(JumpToNode(event.0)));
            },
        );
        Self {
            owner,
            section,
            origin,
            drag: None,
            focus,
            _jump: jump,
        }
    }

    /// The title of the overlay: the label of the first sub-section.
    fn title(&self) -> &str {
        self.section
            .sub_sections
            .first()
            .map_or(self.section.id.as_str(), |sub| sub.label.as_str())
    }

    fn drag_to(&mut self, position: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        let Some(offset) = self.drag else {
            return;
        };
        let viewport = window.viewport_size();
        let width = overlay_width(&self.section);
        let next = position - offset;
        self.origin = point(
            next.x.min(viewport.width - width).max(px(0.)),
            next.y.min(viewport.height - px(KEEP_VISIBLE)).max(px(0.)),
        );
        cx.notify();
    }

    fn raise(&self, cx: &mut App) {
        let id = self.section.id.clone();
        let _ = self
            .owner
            .update(cx, |overlays, cx| overlays.raise(&id, cx));
    }

    fn close(&self, cx: &mut App) {
        let id = self.section.id.clone();
        let _ = self
            .owner
            .update(cx, |overlays, cx| overlays.close(&id, cx));
    }

    fn drag_listener(cx: &Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moved = weak.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, _, window, cx| {
                    let _ = moved.update(cx, |overlay, cx| {
                        overlay.drag_to(event.position, window, cx);
                    });
                });
                let released = weak.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    let _ = released.update(cx, |overlay, cx| {
                        overlay.drag = None;
                        cx.notify();
                    });
                });
            },
        )
        .absolute()
        .size_0()
    }
}

impl Render for CalcSectionOverlay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        let id_prefix = format!("overlay-{}", self.section.id);
        let collapse = owner.read(cx).collapse().clone();
        let context = CardContext {
            id_prefix: &id_prefix,
            search: &SearchQuery::default(),
            overlays: &owner,
            collapse: &collapse,
            pop_out: None,
            flash: None,
            flash_probe: None,
        };
        let cells = CardCells {
            focus: &self.focus,
            get: |overlay: &mut Self| &mut overlay.focus,
        };
        let card = render_section_card(&self.section, &context, cells, cx);
        let bar = div()
            .flex()
            .items_center()
            .justify_end()
            .h(px(BAR_HEIGHT))
            .px(px(3.))
            .bg(theme.colors.raised)
            .border_b_1()
            .border_color(theme.colors.hairline)
            .child(
                div()
                    .id(format!("{id_prefix}-grip"))
                    .debug_selector(|| format!("{id_prefix}-grip"))
                    .role(Role::Button)
                    .aria_label(format!("Move {} overlay", self.title()))
                    .flex_1()
                    .h_full()
                    .cursor_move()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|overlay, event: &gpui::MouseDownEvent, _, cx| {
                            overlay.drag = Some(event.position - overlay.origin);
                            cx.notify();
                        }),
                    ),
            )
            .child(
                header_button(
                    format!("{id_prefix}-close"),
                    IconName::X,
                    format!("Close {} overlay", self.title()),
                    theme,
                )
                .on_click(cx.listener(|overlay, _, _, cx| overlay.close(cx))),
            );
        gpui::anchored()
            .position(self.origin)
            .child(
                div()
                    .id(format!("{id_prefix}-frame"))
                    .role(Role::Dialog)
                    .aria_label(format!("{} overlay", self.title()))
                    .occlude()
                    .w(overlay_width(&self.section))
                    .rounded(theme.border.panel_radius)
                    .bg(theme.colors.surface)
                    .border_1()
                    .border_color(theme.colors.border_strong)
                    .shadow_lg()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|overlay, _, _, cx| overlay.raise(cx)),
                    )
                    .child(bar)
                    .child(card)
                    .when(self.drag.is_some(), |frame| {
                        frame.child(Self::drag_listener(cx))
                    }),
            )
            .child(self.focus.popup().clone())
            .into_any_element()
    }
}
