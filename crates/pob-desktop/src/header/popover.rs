//! The popovers of the header: one is open at a time, under its button.

use gpui::{
    Anchor, AnyElement, App, Context, FontWeight, IntoElement, MouseButton, SharedString, Window,
    anchored, deferred, div, point, prelude::*, px,
};
use rubigo::{ScrollArea, ScrollAxes, Scrollbar, Theme, layers};

use super::HeaderView;
use crate::rail::RAIL_WIDTH_PX;
use crate::rail::menu::recent_paths;

/// The space for the header over a popover and for a gap under it.
const HEIGHT_MARGIN_PX: f32 = 120.;

/// The space between the agent popover and the rail, and under it.
const AGENT_GAP_PX: f32 = 10.;

/// A popover of the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderPopover {
    /// The class, the level, the points, and the loadouts of the build.
    Character,
    /// The connection of an agent, and its changes to the build.
    Agent,
    /// The build code, the link, and the files of the build.
    Share,
}

impl HeaderPopover {
    const fn title(self) -> &'static str {
        match self {
            Self::Character => "Character",
            Self::Agent => "Agent",
            Self::Share => "Share this build",
        }
    }

    const fn id(self) -> &'static str {
        match self {
            Self::Character => "header-character",
            Self::Agent => "header-agent-panel",
            Self::Share => "header-share-panel",
        }
    }

    const fn width(self) -> f32 {
        match self {
            Self::Character => 360.,
            Self::Agent => 460.,
            Self::Share => 420.,
        }
    }

    /// The corner of the popover that touches the corner of its button.
    const fn corner(self) -> Anchor {
        match self {
            Self::Character => Anchor::TopLeft,
            Self::Agent => Anchor::BottomLeft,
            Self::Share => Anchor::TopRight,
        }
    }
}

impl HeaderView {
    /// The open popover.
    #[must_use]
    pub const fn popover(&self) -> Option<HeaderPopover> {
        self.popover
    }

    /// Opens `popover` in place of the open one. It has the focus, so Tab goes to its first
    /// control.
    pub fn open_popover(
        &mut self,
        popover: HeaderPopover,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.popover.is_none() {
            self.previous_focus = window.focused(cx);
        }
        window.focus(&self.popover_focus, cx);
        self.set_popover(Some(popover), cx);
    }

    /// Opens `popover`, or closes it when it is open.
    pub fn toggle_popover(
        &mut self,
        popover: HeaderPopover,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.popover == Some(popover) {
            self.dismiss_popover(window, cx);
        } else {
            self.open_popover(popover, window, cx);
        }
    }

    /// Closes the open popover and returns the focus to where it was. Returns whether one was
    /// open.
    pub fn dismiss_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let had_focus = self.popover_focus.contains_focused(window, cx);
        let previous = self.previous_focus.take();
        let was_open = self.close_popover(cx);
        if had_focus && let Some(previous) = previous.filter(|focus| focus.is_rendered(window)) {
            window.focus(&previous, cx);
        }
        was_open
    }

    /// Closes the open popover, for a dialog or a page that takes the focus. Returns whether one
    /// was open.
    pub(crate) fn close_popover(&mut self, cx: &mut Context<Self>) -> bool {
        let was_open = self.popover.is_some();
        if was_open {
            self.set_popover(None, cx);
        }
        was_open
    }

    fn set_popover(&mut self, popover: Option<HeaderPopover>, cx: &mut Context<Self>) {
        self.popover = popover;
        self.popover_scroll.set_offset(point(px(0.), px(0.)));
        if popover == Some(HeaderPopover::Character) {
            self.recent_builds = self.recent_builds(cx);
        }
        let shares = popover == Some(HeaderPopover::Share);
        self.share
            .update(cx, |share, cx| share.set_shown(shares, cx));
        cx.notify();
    }

    /// The saved builds other than the open one, from the newest.
    fn recent_builds(&self, cx: &App) -> Vec<String> {
        let session = self.session.read(cx);
        let open = session
            .build()
            .and_then(|build| build.session.active_build_name.as_deref());
        session
            .build_session()
            .library()
            .list_saved_builds()
            .map_or_default(|list| {
                recent_paths(
                    list.builds
                        .iter()
                        .map(|build| (build.path.as_str(), build.modified))
                        .filter(|(path, _)| Some(*path) != open),
                )
            })
    }

    /// The agent popover beside its button, which is at the bottom of the rail.
    pub(super) fn render_agent_popover(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        (self.popover == Some(HeaderPopover::Agent)).then(|| {
            let content = self.agent.clone();
            self.render_popover(HeaderPopover::Agent, content, window, cx)
        })
    }

    /// The frame of `popover` with `content`, for a place under its button. A layer under the
    /// popover takes the clicks outside it, and the lists of its selects draw over both.
    pub(super) fn render_popover(
        &self,
        popover: HeaderPopover,
        content: impl IntoElement,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let view = window.viewport_size();
        let id = popover.id();
        let part = |name: &str| SharedString::from(format!("{id}-{name}"));
        let title = div()
            .font_family(theme.text.heading_family.clone())
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(theme.text.heading)
            .child(popover.title());
        let panel = div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .track_focus(&self.popover_focus)
            .w(px(popover.width()))
            .max_h((view.height - px(HEIGHT_MARGIN_PX)).max(px(200.)))
            .occlude()
            .flex()
            .rounded(theme.border.panel_radius)
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .shadow_lg()
            .text_color(theme.colors.text)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .scroll_area(part("scroll"), ScrollAxes::Vertical, &self.popover_scroll)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(16.))
                    .child(title)
                    .child(content),
            )
            .child(Scrollbar::vertical(part("scrollbar"), &self.popover_scroll));
        let backdrop = div()
            .id(part("backdrop"))
            .w(view.width)
            .h(view.height)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.dismiss_popover(window, cx);
                }),
            );
        let corner = popover.corner();
        let anchored_panel = anchored().anchor(corner);
        let place = div().absolute().bottom(px(-4.));
        let (place, anchored_panel) = match popover {
            HeaderPopover::Character => (place.left_0(), anchored_panel),
            HeaderPopover::Share => (place.right_0(), anchored_panel),
            HeaderPopover::Agent => (
                place,
                anchored_panel.position(point(
                    px(RAIL_WIDTH_PX + AGENT_GAP_PX),
                    view.height - px(AGENT_GAP_PX),
                )),
            ),
        };
        place
            .child(
                deferred(anchored().position(point(px(0.), px(0.))).child(backdrop))
                    .with_priority(layers::POPOVER),
            )
            .child(deferred(anchored_panel.child(panel)).with_priority(layers::POPOVER))
            .into_any_element()
    }
}
