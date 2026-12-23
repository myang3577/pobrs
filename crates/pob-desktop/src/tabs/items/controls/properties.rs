//! The influence, quality, catalyst, and cluster jewel controls of the display item (upstream
//! `displayItemInfluence`, `displayItemQuality`, `displayItemCatalyst`, and
//! `displayItemClusterJewel*`).

use gpui::{
    AppContext, Context, Div, Entity, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use pob_build::{ClusterPatch, ItemCraftPatch};
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::properties::{
    INFLUENCE_TIP, MAX_QUALITY, chosen_influences, picked_influences,
};
use rubigo::{
    NumberField, NumberFieldEvent, OptionIcon, SelectEntry, SelectOption, Slider, SliderEvent,
};

use super::ItemControls;
use super::layout::{
    NUMBER_WIDTH, SLIDER_WIDTH, control_row, craft_row, select, select_with, slider_row,
    subsection, sync_number,
};
use crate::assets::item_art::{base_art_path, item_art_cache, item_art_manifest};
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice::Choice;
use rubigo::TextTooltip;

/// The Added Passives: slider of a cluster jewel and its range.
struct PassiveSlider {
    slider: Entity<Slider>,
    range: (u8, u8),
    committed: Option<(Option<String>, f64)>,
    _subscription: Subscription,
}

/// The property controls of the item.
pub(super) struct PropertyControls {
    influences: [Choice<String>; 2],
    quality: Entity<NumberField>,
    catalyst: Choice<String>,
    catalyst_quality: Entity<NumberField>,
    catalyst_name: Option<String>,
    cluster_skill: Choice<String>,
    passives: Option<PassiveSlider>,
}

/// A whole number of a committed number box.
fn whole(event: &NumberFieldEvent) -> Option<u32> {
    let NumberFieldEvent::Commit(Some(value)) = *event else {
        return None;
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fields hold whole numbers from 0"
    )]
    Some(value.max(0.) as u32)
}

/// An integer box from 0 to `max` labeled `label`.
fn number_box(
    label: &'static str,
    max: u32,
    window: &mut Window,
    cx: &mut Context<ItemControls>,
) -> Entity<NumberField> {
    cx.new(|cx| {
        NumberField::new(Some(0.), window, cx)
            .truncate_to_integer()
            .range(0., f64::from(max))
            .aria_label(label, cx)
    })
}

/// The patch of a changed influence drop-down `index`.
fn influence_patch(
    controls: &ItemControls,
    index: usize,
    name: &str,
    cx: &gpui::App,
) -> Option<ItemCraftPatch> {
    let item = controls.item(cx)?;
    let picked = picked_influences(&item.craft_state);
    Some(ItemCraftPatch {
        influences: Some(chosen_influences(&picked, index, name)),
        ..ItemCraftPatch::default()
    })
}

/// An influence drop-down.
fn influence_choice(
    index: usize,
    subscriptions: &mut Vec<Subscription>,
    cx: &mut Context<ItemControls>,
) -> Choice<String> {
    let (choice, subscription) = Choice::new(
        select(
            format!("item-influence-{index}"),
            format!("Influence {}", index + 1),
            "",
            cx,
        ),
        move |c: &ItemControls| c.properties.influences.get(index),
        move |c: &mut ItemControls, name: String, cx| {
            if let Some(patch) = influence_patch(c, index, &name, cx) {
                c.patch(patch, cx);
            }
        },
        cx,
    );
    subscriptions.push(subscription);
    choice
}

impl PropertyControls {
    pub(super) fn new(
        window: &mut Window,
        subscriptions: &mut Vec<Subscription>,
        cx: &mut Context<ItemControls>,
    ) -> Self {
        let quality = number_box("Item quality", MAX_QUALITY, window, cx);
        subscriptions.push(
            cx.subscribe(&quality, |c: &mut ItemControls, _, event, cx| {
                let Some(quality) = whole(event) else {
                    return;
                };
                if c.item(cx)
                    .is_some_and(|item| item.craft_state.quality != Some(quality))
                {
                    c.patch(
                        ItemCraftPatch {
                            quality: Some(quality),
                            ..ItemCraftPatch::default()
                        },
                        cx,
                    );
                }
            }),
        );
        let catalyst_quality = number_box("Catalyst quality", 0, window, cx);
        subscriptions.push(cx.subscribe(
            &catalyst_quality,
            |c: &mut ItemControls, _, event, cx| {
                let Some(quality) = whole(event) else {
                    return;
                };
                c.patch(
                    ItemCraftPatch {
                        catalyst_quality: Some(quality),
                        ..ItemCraftPatch::default()
                    },
                    cx,
                );
            },
        ));
        let art_cache = item_art_cache(cx);
        let (catalyst, catalyst_sub) = Choice::new(
            select_with(
                "item-catalyst",
                "Item catalyst",
                "",
                |select, _| select.image_cache(art_cache),
                cx,
            ),
            |c: &ItemControls| Some(&c.properties.catalyst),
            |c: &mut ItemControls, name: String, cx| c.set_catalyst(name, cx),
            cx,
        );
        let (cluster_skill, skill_sub) = Choice::new(
            select("cluster-skill", "Cluster jewel skill", "Select a skill", cx),
            |c: &ItemControls| Some(&c.properties.cluster_skill),
            |c: &mut ItemControls, skill_id: String, cx| {
                let Some(count) = c
                    .item(cx)
                    .and_then(|item| item.craft_state.cluster.as_ref())
                    .map(|cluster| cluster.passive_count)
                else {
                    return;
                };
                c.set_cluster(skill_id, count, cx);
            },
            cx,
        );
        subscriptions.extend([catalyst_sub, skill_sub]);
        Self {
            influences: [
                influence_choice(0, subscriptions, cx),
                influence_choice(1, subscriptions, cx),
            ],
            quality,
            catalyst,
            catalyst_quality,
            catalyst_name: None,
            cluster_skill,
            passives: None,
        }
    }

    /// Shows the properties of `item`.
    pub(super) fn sync(
        controls: &mut ItemControls,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        let state = &item.craft_state;
        let this = &mut controls.properties;
        let picked = picked_influences(state);
        let options: Vec<(String, String)> =
            std::iter::once(("Influence".to_owned(), String::new()))
                .chain(
                    state
                        .influence_options
                        .iter()
                        .map(|name| (name.clone(), name.clone())),
                )
                .collect();
        for (index, choice) in this.influences.iter_mut().enumerate() {
            let shown = picked.get(index).cloned().unwrap_or_default();
            choice.set(options.clone(), Some(&shown), busy, cx);
        }
        let max_catalyst = state.max_catalyst_quality;
        this.catalyst_quality.update(cx, |field, _| {
            field.set_range(0., f64::from(max_catalyst));
        });
        sync_number(&this.quality, state.quality.unwrap_or(0), false, busy, cx);
        sync_number(
            &this.catalyst_quality,
            state.catalyst_quality.unwrap_or(max_catalyst),
            this.catalyst_name != state.catalyst,
            busy,
            cx,
        );
        this.catalyst_name.clone_from(&state.catalyst);
        let manifest = (!state.catalyst_options.is_empty())
            .then(|| item_art_manifest(controls.session.read(cx).build_session(), controls.game))
            .flatten();
        let catalysts = std::iter::once((SelectEntry::option("Catalyst"), String::new()))
            .chain(state.catalyst_options.iter().map(|catalyst| {
                let label = format!("{} ({})", catalyst.name, catalyst.modifiers);
                let mut option = SelectOption::new(label);
                option.icon = manifest
                    .as_deref()
                    .and_then(|manifest| base_art_path(manifest, &catalyst.base_id))
                    .map(OptionIcon::Asset);
                (SelectEntry::Option(option), catalyst.name.clone())
            }))
            .collect();
        let catalyst = state.catalyst.clone().unwrap_or_default();
        this.catalyst
            .set_entries(catalysts, Some(&catalyst), busy, cx);
        if let Some(cluster) = &state.cluster {
            let skills = cluster
                .skills
                .iter()
                .map(|skill| (skill.name.clone(), skill.id.clone()))
                .collect();
            this.cluster_skill
                .set(skills, cluster.skill_id.as_ref(), busy, cx);
            Self::sync_passives(controls, cluster, busy, cx);
        }
    }

    /// Shows the Added Passives: slider of `cluster`.
    fn sync_passives(
        controls: &mut ItemControls,
        cluster: &pob_build::ClusterState,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        let range = (cluster.min_passives, cluster.max_passives);
        if controls
            .properties
            .passives
            .as_ref()
            .map(|passives| passives.range)
            != Some(range)
        {
            let slider = cx.new(|cx| {
                Slider::new(
                    "cluster-passives",
                    f64::from(range.0),
                    f64::from(range.1),
                    1.,
                    f64::from(cluster.passive_count),
                    cx,
                )
                .width(px(SLIDER_WIDTH))
                .aria_label("Added Passives")
            });
            let subscription = cx.subscribe(&slider, |c: &mut ItemControls, _, event, cx| {
                if let SliderEvent::Release(value) = *event {
                    c.commit_passives(value, cx);
                }
            });
            controls.properties.passives = Some(PassiveSlider {
                slider,
                range,
                committed: None,
                _subscription: subscription,
            });
        }
        if let Some(passives) = &mut controls.properties.passives {
            let disabled = busy || cluster.skill_id.is_none();
            super::roll::sync(
                &passives.slider,
                &mut passives.committed,
                cluster.skill_id.clone(),
                f64::from(cluster.passive_count),
                disabled,
                cx,
            );
        }
    }

    /// The influence, quality, catalyst, and cluster jewel rows of `item`.
    pub(super) fn render(
        &self,
        item: &DisplayItemView,
        cx: &mut Context<ItemControls>,
    ) -> Vec<Div> {
        let state = &item.craft_state;
        let mut rows = Vec::new();
        if !state.influence_options.is_empty() {
            rows.push(craft_row().children(self.influences.iter().enumerate().map(
                |(index, choice)| {
                    div()
                        .id(SharedString::from(format!("influence-tip-{index}")))
                        .tooltip(|_, cx| cx.new(|_| TextTooltip(INFLUENCE_TIP.into())).into())
                        .child(choice.tagged(cx))
                },
            )));
        }
        rows.push(craft_row().child(control_row(
            "Quality:",
            tagged(
                "item-quality".to_owned(),
                div().w(px(NUMBER_WIDTH)).child(self.quality.clone()),
            ),
            false,
            cx,
        )));
        if !state.catalyst_options.is_empty() {
            let mut row = craft_row().child(self.catalyst.tagged(cx));
            if state.catalyst.is_some() {
                row = row.child(tagged(
                    "catalyst-quality".to_owned(),
                    div()
                        .w(px(NUMBER_WIDTH))
                        .child(self.catalyst_quality.clone()),
                ));
            }
            rows.push(row);
        }
        if state.cluster.is_some() {
            let mut section = subsection().child(self.cluster_skill.tagged(cx));
            if let Some(passives) = &self.passives {
                section = section.child(slider_row(
                    "Added Passives:",
                    tagged("cluster-passives".to_owned(), passives.slider.clone()),
                    cx,
                ));
            }
            rows.push(section);
        }
        rows
    }
}

impl ItemControls {
    /// Sets the catalyst of the item: a new catalyst keeps the quality, or gets full quality.
    fn set_catalyst(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(item) = self.item(cx) else {
            return;
        };
        let state = &item.craft_state;
        let patch = if name.is_empty() {
            ItemCraftPatch {
                catalyst: Some(None),
                ..ItemCraftPatch::default()
            }
        } else {
            let max = state.max_catalyst_quality;
            ItemCraftPatch {
                catalyst: Some(Some(name)),
                catalyst_quality: state.catalyst_quality.is_none().then_some(max),
                ..ItemCraftPatch::default()
            }
        };
        self.patch(patch, cx);
    }

    /// Enchants the cluster jewel with `skill_id` and `count` added passives.
    fn set_cluster(&mut self, skill_id: String, count: u8, cx: &mut Context<Self>) {
        self.patch(
            ItemCraftPatch {
                cluster: Some(ClusterPatch {
                    skill_id,
                    passive_count: count,
                }),
                ..ItemCraftPatch::default()
            },
            cx,
        );
    }

    /// Applies the Added Passives: slider once it is let go at a new count.
    fn commit_passives(&mut self, value: f64, cx: &mut Context<Self>) {
        let Some(cluster) = self
            .item(cx)
            .and_then(|item| item.craft_state.cluster.clone())
        else {
            return;
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the slider holds a whole number of passives"
        )]
        let count = value.round() as u8;
        if let Some(skill_id) = cluster.skill_id.filter(|_| count != cluster.passive_count) {
            self.set_cluster(skill_id, count, cx);
        }
    }
}
