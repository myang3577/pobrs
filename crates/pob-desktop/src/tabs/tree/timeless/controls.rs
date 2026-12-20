//! Child control construction and event subscription wiring for [`TimelessFinderEntity`].

use gpui::{AppContext, Context, Entity, Subscription, Window};
use pob_session::settings::view_state::TimelessFinderView;
use rubigo::{
    Select, SelectEntry, SelectEvent, Slider, SliderEvent, TextArea, TextAreaEvent, TextInput,
    TextInputEvent,
};

use super::saved::DEVOTION_MODIFIERS;
use super::search_list::REQUIRED_SLIDER;
use super::state::{SearchListTab, TimelessFinderEntity};

pub(super) struct FinderControls {
    pub(super) jewel_select: Entity<Select>,
    pub(super) conqueror_select: Entity<Select>,
    pub(super) socket_select: Entity<Select>,
    pub(super) outcome_select: Entity<Select>,
    pub(super) devotion1_select: Entity<Select>,
    pub(super) devotion2_select: Entity<Select>,
    pub(super) node_select: Entity<Select>,
    pub(super) fallback_select: Entity<Select>,
    pub(super) distance_slider: Entity<Slider>,
    pub(super) primary_slider: Entity<Slider>,
    pub(super) secondary_slider: Entity<Slider>,
    pub(super) minimum_slider: Entity<Slider>,
    pub(super) total_min_input: Entity<TextInput>,
    pub(super) list_input: Entity<TextArea>,
}

fn build_socket_select(cx: &mut Context<TimelessFinderEntity>) -> Entity<Select> {
    let preview_owner = cx.entity().downgrade();
    cx.new(|cx| {
        Select::new("tf-socket", Vec::new(), cx)
            .aria_label("Jewel Socket")
            .compact()
            .closed_tooltip(true)
            .option_tooltip(move |entry_ix, _, cx| {
                preview_owner
                    .update(cx, |finder, cx| finder.render_socket_preview(entry_ix, cx))
                    .ok()
                    .flatten()
            })
    })
}

pub(super) fn build_controls(
    saved: &TimelessFinderView,
    node_distance: u32,
    fallback_stats: &[(String, String)],
    window: &mut Window,
    cx: &mut Context<TimelessFinderEntity>,
) -> FinderControls {
    let fallback_idx = saved
        .fallback_weight_mode
        .and_then(|m| m.checked_sub(1))
        .map_or(0, |m| {
            (m as usize).min(fallback_stats.len().saturating_sub(1))
        });
    let devotion_entries: Vec<SelectEntry> = DEVOTION_MODIFIERS
        .iter()
        .map(|&name| SelectEntry::option(name))
        .collect();
    let dev1_idx = saved.devotion_variant1.saturating_sub(1).min(16) as usize;
    let dev2_idx = saved.devotion_variant2.saturating_sub(1).min(16) as usize;
    let fallback_entries: Vec<SelectEntry> = fallback_stats
        .iter()
        .map(|(label, _)| SelectEntry::option(format!("Sort by {label}")))
        .collect();
    let initial_desired = saved.search_list.clone().unwrap_or_default();

    FinderControls {
        jewel_select: cx.new(|cx| {
            Select::new("tf-jewel", Vec::new(), cx)
                .aria_label("Jewel Type")
                .compact()
        }),
        conqueror_select: cx.new(|cx| {
            Select::new("tf-conqueror", Vec::new(), cx)
                .aria_label("Conqueror")
                .compact()
        }),
        socket_select: build_socket_select(cx),
        outcome_select: cx.new(|cx| {
            Select::new("tf-outcome", Vec::new(), cx)
                .aria_label("Required ascendancy outcome")
                .compact()
        }),
        devotion1_select: cx.new(|cx| {
            Select::new("tf-devotion-1", devotion_entries.clone(), cx)
                .aria_label("First Devotion modifier")
                .compact()
                .selected(Some(dev1_idx))
        }),
        devotion2_select: cx.new(|cx| {
            Select::new("tf-devotion-2", devotion_entries, cx)
                .aria_label("Second Devotion modifier")
                .compact()
                .selected(Some(dev2_idx))
        }),
        node_select: cx.new(|cx| {
            Select::new("tf-node-search", vec![SelectEntry::option("...")], cx)
                .aria_label("Search for Node")
                .filterable(true)
                .compact()
                .selected(Some(0))
        }),
        fallback_select: cx.new(|cx| {
            Select::new("tf-fallback-mode", fallback_entries, cx)
                .aria_label("Fallback Weight Mode")
                .compact()
                .selected(Some(fallback_idx))
        }),
        distance_slider: cx.new(|cx| {
            Slider::new("tf-distance", 0.0, 10.0, 1.0, f64::from(node_distance), cx)
                .aria_label("Node Distance")
        }),
        primary_slider: cx.new(|cx| {
            Slider::new("tf-primary", 0.0, 10.0, 0.001, 1.0, cx).aria_label("Primary Node Weight")
        }),
        secondary_slider: cx.new(|cx| {
            Slider::new("tf-secondary", 0.0, 10.0, 0.001, 1.0, cx)
                .aria_label("Secondary Node Weight")
        }),
        minimum_slider: cx.new(|cx| {
            Slider::new("tf-minimum", 0.0, REQUIRED_SLIDER, 1.0, 0.0, cx)
                .aria_label("Minimum Node Weight")
        }),
        total_min_input: cx.new(|cx| TextInput::new(window, cx).compact()),
        list_input: cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label(SearchListTab::Desired.label())
                .mono()
                .text_content(initial_desired)
        }),
    }
}

pub(super) fn wire_subscriptions(
    controls: &FinderControls,
    cx: &mut Context<TimelessFinderEntity>,
) -> Vec<Subscription> {
    let mut subs = wire_select_subscriptions(controls, cx);
    subs.extend(wire_slider_and_input_subscriptions(controls, cx));
    subs
}

fn wire_select_subscriptions(
    controls: &FinderControls,
    cx: &mut Context<TimelessFinderEntity>,
) -> Vec<Subscription> {
    vec![
        cx.subscribe(&controls.jewel_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            if let Some(&id) = this.jewel_ids.get(ix) {
                this.select_jewel_type(id, cx);
            }
        }),
        cx.subscribe(&controls.conqueror_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            if let Some(name) = this.conqueror_names.get(ix).cloned() {
                this.select_conqueror(&name, cx);
            }
        }),
        cx.subscribe(&controls.socket_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            if let Some(&node_id) = this.socket_ids.get(ix) {
                this.select_socket(node_id, cx);
            }
        }),
        cx.subscribe(&controls.outcome_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            if let Some(outcome) = this.outcome_ids.get(ix).cloned() {
                this.select_ascendancy_outcome(outcome.as_deref(), cx);
            }
        }),
        cx.subscribe(&controls.devotion1_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            this.saved.devotion_variant1 = u32::try_from(ix + 1).unwrap_or(1);
            this.persist_saved(cx);
            cx.notify();
        }),
        cx.subscribe(&controls.devotion2_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            this.saved.devotion_variant2 = u32::try_from(ix + 1).unwrap_or(1);
            this.persist_saved(cx);
            cx.notify();
        }),
        cx.subscribe(&controls.node_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            if let Some(id) = this.node_ids.get(ix).cloned() {
                this.select_node_mod(id, cx);
            }
        }),
        cx.subscribe(&controls.fallback_select, |this, _, event, cx| {
            let SelectEvent::Change(ix) = *event else {
                return;
            };
            this.saved.fallback_weight_mode = Some(u32::try_from(ix + 1).unwrap_or(1));
            this.persist_saved(cx);
            cx.notify();
        }),
    ]
}

fn wire_slider_and_input_subscriptions(
    controls: &FinderControls,
    cx: &mut Context<TimelessFinderEntity>,
) -> Vec<Subscription> {
    vec![
        cx.subscribe(&controls.distance_slider, |this, _, event, cx| {
            let SliderEvent::Change(val) = *event else {
                return;
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Slider clamped to 0..=10."
            )]
            let dist = val.round().clamp(0.0, 10.0) as u32;
            this.set_node_distance(dist, cx);
        }),
        cx.subscribe(&controls.primary_slider, |this, _, event, cx| {
            let SliderEvent::Change(val) = *event else {
                return;
            };
            this.set_weight_primary(val, cx);
        }),
        cx.subscribe(&controls.secondary_slider, |this, _, event, cx| {
            let SliderEvent::Change(val) = *event else {
                return;
            };
            this.set_weight_secondary(val, cx);
        }),
        cx.subscribe(&controls.minimum_slider, |this, _, event, cx| {
            let SliderEvent::Change(val) = *event else {
                return;
            };
            this.set_weight_minimum(val, cx);
        }),
        cx.subscribe(&controls.total_min_input, |this, input, event, cx| {
            if *event == TextInputEvent::Change {
                let raw = input.read(cx).text().to_string();
                let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
                if digits != raw {
                    input.update(cx, |field, cx| field.set_text(digits.clone(), cx));
                }
                this.total_min_weight = digits.parse::<f64>().ok();
                cx.notify();
            }
        }),
        cx.subscribe(&controls.list_input, |this, input, event, cx| {
            if *event == TextAreaEvent::Change {
                let text = input.read(cx).text().to_string();
                this.set_active_list_text(text, cx);
            }
        }),
    ]
}
