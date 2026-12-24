//! Rendering of [`super::GemSelect`]: the closed field, its tooltip, and the preview of the
//! highlighted gem.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, Render, Role, SharedString, Stateful, Styled, Window, div, prelude::*, px,
};
use rubigo::{Icon, IconName, Theme, focus_ring};

use super::super::gem_icon::{FIELD_ICON_PX, gem_art_manifest, gem_icon};
use super::super::previews::{
    LoadedGemTooltip, beside, bounds_probe, lockable_tooltip, tooltip_at_side,
};
use super::{GemBoxActive, GemSelect, LockedGemTooltip};
use crate::widgets::colors;
use crate::widgets::gem_tooltip::{GemTooltipCard, GemTooltipState};
use crate::widgets::stat_deltas::render_stat_diff_section;

const FIELD_HEIGHT_PX: f32 = 40.0;

impl GemSelect {
    /// The closed field: the icon and the name of the gem, or the invitation to add one.
    fn render_field(&self, icon: Div, cx: &Context<Self>) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let disabled = self.is_disabled();
        let border = theme.controls.select.border;
        let (icon, name, color, weight) = match &self.current_gem {
            Some(gem) => (
                icon,
                SharedString::from(gem.name_spec.clone()),
                colors::gem_color(gem.color.as_deref(), theme.colors.text),
                FontWeight::SEMIBOLD,
            ),
            None => (
                icon.flex().items_center().justify_center().child(
                    Icon::new(IconName::Plus)
                        .size(px(18.))
                        .color(theme.colors.text_muted),
                ),
                "Add a gem".into(),
                theme.colors.text_muted,
                FontWeight::NORMAL,
            ),
        };
        div()
            .id(SharedString::from(format!(
                "gem-field-{}-{}",
                self.group_index, self.gem_index
            )))
            .role(Role::ComboBox)
            .aria_label(name.clone())
            .aria_expanded(self.is_open())
            .w_full()
            .h(px(FIELD_HEIGHT_PX))
            .pl(px(6.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(theme.border.radius)
            .bg(theme.controls.select.bg.normal)
            .border_1()
            .border_color(if self.is_open() {
                border.active
            } else {
                border.normal
            })
            .child(icon)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(weight)
                    .text_color(color)
                    .child(name),
            )
            .when(!disabled, |field| {
                field
                    .track_focus(&self.trigger_focus)
                    .focus_visible(|style| focus_ring(style, theme))
                    .cursor_pointer()
                    .when(!self.is_open(), |field| {
                        field.hover(|style| style.border_color(border.hover))
                    })
                    .on_key_down(cx.listener(Self::on_field_key_down))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            // The shell takes the focus of a click.
                            window.prevent_default();
                            if this.is_open() {
                                this.close(window, cx);
                            } else {
                                this.open(window, cx);
                            }
                        }),
                    )
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .size(px(16.))
                            .color(theme.colors.text_muted),
                    )
            })
    }

    /// The keys that open a drop-down open the list.
    fn on_field_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opens = matches!(
            event.keystroke.key.as_str(),
            "enter" | "space" | "down" | "up"
        );
        if opens && !event.keystroke.modifiers.modified() {
            cx.stop_propagation();
            self.open(window, cx);
        }
    }

    /// The tooltip of the closed box while the pointer is on it.
    fn live_closed_tooltip(&self) -> Option<LockedGemTooltip> {
        if self.is_open() || !self.hovered_box {
            return None;
        }
        Some(LockedGemTooltip {
            socket: (self.group_index, self.gem_index),
            bounds: self.box_bounds.get(),
            name_spec: self.current_gem.as_ref()?.name_spec.clone(),
            loaded: self.closed_tooltip.clone(),
        })
    }

    fn render_choice_tooltip(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.is_open() {
            return None;
        }
        let opt = self.active_choice_gem()?;
        let preview = self.choice_preview.as_ref();
        // Picking the chosen gem changes nothing.
        let compared = preview.filter(|_| !self.is_current(opt));
        let diff = compared.and_then(|preview| {
            let heading = "Selecting this gem will give you";
            render_stat_diff_section(heading, &preview.deltas, Theme::get(cx))
        });
        let card = gem_card(opt.name.clone(), preview.map(|preview| &preview.gem))
            .footer(diff.map(IntoElement::into_any_element));
        Some(tooltip_at_side(self.list_bounds.get(), window, card))
    }

    fn render_closed_tooltip(&mut self, window: &Window, cx: &App) -> Option<AnyElement> {
        let live = self.live_closed_tooltip();
        lockable_tooltip(&mut self.closed_lock, live, window, cx, |tip, _| {
            let card = div()
                .debug_selector(|| "gem-closed-tooltip".to_owned())
                .child(gem_card(tip.name_spec.clone(), tip.loaded.as_ref()));
            Some((beside(tip.bounds), card))
        })
    }
}

/// The tooltip card of gem `name_spec`, while its tooltip loads and after.
pub(super) fn gem_card(name_spec: String, loaded: Option<&LoadedGemTooltip>) -> GemTooltipCard {
    let (state, art) = match loaded {
        Some(loaded) => (
            match &loaded.tooltip {
                Ok(tip) => GemTooltipState::Ready(tip.clone()),
                Err(err) => GemTooltipState::Error(err.clone()),
            },
            loaded.art.clone(),
        ),
        None => (GemTooltipState::Loading, None),
    };
    GemTooltipCard::new(name_spec, state).framed().art(art)
}

impl Render for GemSelect {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let manifest = gem_art_manifest(&self.session, cx);
        let base_id = self
            .current_gem
            .as_ref()
            .and_then(|gem| gem.base_id.as_deref());
        let icon = gem_icon(manifest.as_deref(), base_id, FIELD_ICON_PX, window, cx);
        let choice_tooltip = self.render_choice_tooltip(window, cx);
        let closed_tooltip = self.render_closed_tooltip(window, cx);
        let list = self.list.as_ref().map(|list| self.render_list(list, cx));

        div()
            .id(SharedString::from(format!(
                "gem-select-{}-{}",
                self.group_index, self.gem_index
            )))
            .debug_selector({
                let idx = self.gem_index;
                move || format!("gem-select-slot-{idx}")
            })
            .relative()
            .w_full()
            .on_hover(cx.listener(|this, hovered: &bool, window, cx| {
                let live = this.live_closed_tooltip();
                let locked = this.closed_lock.sync(window, cx, || live).locked;
                this.hovered_box = *hovered;
                if *hovered && !this.is_open() && !locked {
                    this.ensure_closed_tooltip(cx);
                }
                cx.emit(GemBoxActive(*hovered || this.is_open()));
                cx.notify();
            }))
            .child(bounds_probe(Rc::clone(&self.box_bounds)))
            .child(self.render_field(icon, cx))
            .children(list)
            .children(choice_tooltip)
            .children(closed_tooltip)
    }
}
