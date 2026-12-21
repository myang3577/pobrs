//! "Modifier sorting:" and the "Prefix:" and "Suffix:" drop-downs of a crafted item, each with
//! its "Roll:" slider and a "Roll N:" slider for each later value that rolls separately (upstream
//! `craftingSorting`, `displayItemAffix`, `displayItemAffixRange`, and `displayItemAffixRoll`).

use std::sync::Arc;

use gpui::{AppContext, Context, Div, Entity, ParentElement, Styled, Subscription, Task, div, px};
use pob_build::{AffixGroupOption, AffixQuery, AffixType, ItemAffixSlot};
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::affixes::{
    MAX_ROLLS, ROLL_STEPS, affix_type_label, group_key, group_label, group_of_tier, has_roll,
    later_roll_positions, middle_tier_id, roll_patch, slot_groups, slot_keys, slot_number,
    slot_patch, slot_position, taken_keys,
};
use pob_session::views::items::mod_dialogs::sort_by_score;
use rubigo::{Select, Slider, SliderEvent};

use super::ItemControls;
use super::layout::{SLIDER_WIDTH, control_row, select, select_with, slider_row, subsection};
use crate::session::SessionController;
use crate::tabs::items::dialogs::ranking::ModRanking;
use crate::tabs::items::dialogs::sort_options;
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice::Choice;
use crate::tabs::items::select::option_tooltips::OptionTooltips;
use crate::widgets::colors;

/// A "Roll N:" slider of a later value of an affix that rolls separately.
struct LaterRoll {
    slider: Entity<Slider>,
    committed: Option<(ItemAffixSlot, f64)>,
    _subscription: Subscription,
}

/// The drop-down and the "Roll:" sliders of an affix slot.
struct AffixRow {
    choice: Choice<Option<String>>,
    /// The tooltips of the options: the lines of the middle tier of each group.
    tooltips: OptionTooltips,
    slider: Entity<Slider>,
    committed: Option<(ItemAffixSlot, f64)>,
    /// The sliders of the second to the last value that rolls.
    later: Vec<LaterRoll>,
    _subscriptions: [Subscription; 2],
}

/// The prefix and suffix pools of the item at a build revision.
struct Pools {
    revision: u64,
    prefixes: Vec<AffixGroupOption>,
    suffixes: Vec<AffixGroupOption>,
}

/// The affix slot controls of a crafted item.
pub(super) struct AffixControls {
    sort: Choice<String>,
    ranking: ModRanking<ItemControls>,
    pools: Option<Pools>,
    error: Option<String>,
    load: Option<(u64, Task<()>)>,
    rows: Vec<AffixRow>,
}

impl AffixControls {
    pub(super) fn new(
        session: &Entity<SessionController>,
        subscriptions: &mut Vec<Subscription>,
        cx: &mut Context<ItemControls>,
    ) -> Self {
        let (sort, subscription) = Choice::new(
            select("affix-sort", "Modifier sorting", "", cx),
            |c: &ItemControls| Some(&c.affixes.sort),
            |c: &mut ItemControls, stat, cx| {
                c.affixes.ranking.set_stat(stat, cx);
                c.resync(cx);
            },
            cx,
        );
        subscriptions.push(subscription);
        Self {
            sort,
            ranking: ModRanking::new(
                session.clone(),
                |c: &mut ItemControls| &mut c.affixes.ranking,
                ItemControls::resync,
            ),
            pools: None,
            error: None,
            load: None,
            rows: Vec::new(),
        }
    }

    /// The groups of `affix_type`, sorted by the change of the sort stat when the middle tier of
    /// each group is added.
    fn sorted(&self, affix_type: AffixType) -> Vec<AffixGroupOption> {
        let Some(pools) = &self.pools else {
            return Vec::new();
        };
        let mut groups = if affix_type == AffixType::Prefix {
            pools.prefixes.clone()
        } else {
            pools.suffixes.clone()
        };
        if self.ranking.sorting() {
            sort_by_score(&mut groups, |group| {
                middle_tier_id(group).map_or(f64::NEG_INFINITY, |id| self.ranking.score(id))
            });
        }
        groups
    }

    /// Shows the affix slots of `item`, and loads its pools at a new build revision.
    pub(super) fn sync(
        controls: &mut ItemControls,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<ItemControls>,
    ) {
        let slots = &item.craft_state.affix_slots;
        if slots.is_empty() || !controls.loaded(cx) {
            controls.affixes.rows.clear();
            return;
        }
        let stat = controls.affixes.ranking.stat().to_owned();
        controls
            .affixes
            .sort
            .set(sort_options(controls.game), Some(&stat), false, cx);
        Self::load_pools(controls, cx);
        Self::request_previews(controls, cx);
        Self::ensure_rows(controls, slots, cx);
        let this = &mut controls.affixes;
        let all: Vec<AffixGroupOption> = this
            .pools
            .iter()
            .flat_map(|pools| pools.prefixes.iter().chain(&pools.suffixes))
            .cloned()
            .collect();
        let keys = slot_keys(slots, &all);
        let (prefixes, suffixes) = (
            this.sorted(AffixType::Prefix),
            this.sorted(AffixType::Suffix),
        );
        let revision = controls.session.read(cx).build_revision();
        let item_id = controls.item_id;
        for (index, (row, slot)) in this.rows.iter_mut().zip(slots).enumerate() {
            let groups = if slot.affix_type == AffixType::Prefix {
                &prefixes
            } else {
                &suffixes
            };
            let current = slot
                .affix_id
                .as_deref()
                .and_then(|id| group_of_tier(groups, id));
            let taken = taken_keys(&keys, index);
            let shown: Vec<&AffixGroupOption> = groups
                .iter()
                .filter(|group| Some(*group) == current || !taken.contains(&group_key(group)))
                .collect();
            let options: Vec<(String, Option<String>)> = std::iter::once(("None".to_owned(), None))
                .chain(
                    shown
                        .iter()
                        .map(|group| (group_label(group), Some(group_key(group)))),
                )
                .collect();
            // Upstream adds the middle tier of a group (`main.defaultItemAffixQuality`).
            let middle = |group: &AffixGroupOption| {
                let id = middle_tier_id(group)?;
                let tier = group.tiers.iter().find(|tier| tier.id == id)?;
                Some((tier.id.clone(), tier.lines.clone()))
            };
            row.tooltips.set_modifiers(
                std::iter::once(None).chain(shown.iter().map(|group| middle(group))),
                Arc::new(move |session, ids| session.item_affix_previews(item_id, ids)),
                revision,
            );
            let selected = current.map(group_key);
            row.choice.set(options, Some(&selected), busy, cx);
            let position = slot_position(slot, current);
            super::roll::sync(
                &row.slider,
                &mut row.committed,
                slot.clone(),
                position,
                busy,
                cx,
            );
            for (later, position) in row.later.iter_mut().zip(later_roll_positions(slot)) {
                super::roll::sync(
                    &later.slider,
                    &mut later.committed,
                    slot.clone(),
                    position,
                    busy,
                    cx,
                );
            }
        }
    }

    /// Loads the prefix and suffix pools of the item once per build revision.
    fn load_pools(controls: &mut ItemControls, cx: &mut Context<ItemControls>) {
        let revision = controls.session.read(cx).build_revision();
        let this = &controls.affixes;
        if this
            .pools
            .as_ref()
            .is_some_and(|pools| pools.revision == revision)
            || this.load.as_ref().is_some_and(|(at, _)| *at == revision)
        {
            return;
        }
        let item_id = controls.item_id;
        let query = |affix_type| AffixQuery {
            affix_type: Some(affix_type),
            ..AffixQuery::default()
        };
        let task = controls.session.read(cx).query(
            move |session| {
                let prefixes =
                    session.available_item_affixes(item_id, &query(AffixType::Prefix))?;
                let suffixes =
                    session.available_item_affixes(item_id, &query(AffixType::Suffix))?;
                Ok((prefixes, suffixes))
            },
            cx,
        );
        let task = cx.spawn(async move |controls, cx| {
            let result = task.await;
            let _ = controls.update(cx, |controls, cx| {
                let this = &mut controls.affixes;
                this.load = None;
                match result {
                    Ok((prefixes, suffixes)) => {
                        this.error = None;
                        this.pools = Some(Pools {
                            revision,
                            prefixes: slot_groups(&prefixes.groups, AffixType::Prefix),
                            suffixes: slot_groups(&suffixes.groups, AffixType::Suffix),
                        });
                    }
                    Err(error) => this.error = Some(error.to_string()),
                }
                controls.resync(cx);
            });
        });
        controls.affixes.load = Some((revision, task));
    }

    /// Asks for the item texts after the middle tier of each group, which the sort ranks.
    fn request_previews(controls: &mut ItemControls, cx: &mut Context<ItemControls>) {
        let this = &mut controls.affixes;
        let keys: Vec<String> = if this.ranking.sorting() {
            this.pools
                .iter()
                .flat_map(|pools| pools.prefixes.iter().chain(&pools.suffixes))
                .filter_map(middle_tier_id)
                .map(str::to_owned)
                .collect()
        } else {
            Vec::new()
        };
        let item_id = controls.item_id;
        this.ranking.request(
            keys,
            move |session, ids| session.item_affix_previews(item_id, ids),
            cx,
        );
    }

    /// Makes a drop-down and a slider for each of `slots`.
    fn ensure_rows(
        controls: &mut ItemControls,
        slots: &[ItemAffixSlot],
        cx: &mut Context<ItemControls>,
    ) {
        controls.affixes.rows.truncate(slots.len());
        while controls.affixes.rows.len() < slots.len() {
            let index = controls.affixes.rows.len();
            let label = format!(
                "{} {}",
                affix_type_label(slots[index].affix_type),
                slot_number(slots, index)
            );
            let tooltips = OptionTooltips::default();
            let attached = tooltips.clone();
            let (session, owner) = (controls.session.clone(), cx.entity().downgrade());
            let configure =
                move |select, cx: &mut Context<Select>| attached.attach(select, session, owner, cx);
            let (choice, choice_sub) = Choice::new(
                select_with(
                    format!("affix-slot-{index}"),
                    label.clone(),
                    "None",
                    configure,
                    cx,
                ),
                move |c: &ItemControls| c.affixes.rows.get(index).map(|row| &row.choice),
                move |c: &mut ItemControls, key: Option<String>, cx| {
                    c.set_affix(index, key, None, &[], cx);
                },
                cx,
            );
            let slider = roll_slider(format!("affix-roll-{index}"), format!("{label} roll"), cx);
            let slider_sub = cx.subscribe(&slider, move |c: &mut ItemControls, _, event, cx| {
                if let SliderEvent::Release(position) = *event {
                    c.commit_affix_roll(index, position, cx);
                }
            });
            let later = (1..MAX_ROLLS)
                .map(|roll| {
                    let slider = roll_slider(
                        format!("affix-roll-{index}-{roll}"),
                        format!("{label} roll {}", roll + 1),
                        cx,
                    );
                    let subscription =
                        cx.subscribe(&slider, move |c: &mut ItemControls, _, event, cx| {
                            if let SliderEvent::Release(position) = *event {
                                c.commit_later_roll(index, roll, position, cx);
                            }
                        });
                    LaterRoll {
                        slider,
                        committed: None,
                        _subscription: subscription,
                    }
                })
                .collect();
            controls.affixes.rows.push(AffixRow {
                choice,
                tooltips,
                slider,
                committed: None,
                later,
                _subscriptions: [choice_sub, slider_sub],
            });
        }
    }

    /// The sorting and the affix slots, or nothing for an item that is not crafted.
    pub(super) fn render(
        &self,
        item: &DisplayItemView,
        cx: &mut Context<ItemControls>,
    ) -> Option<Div> {
        let slots = &item.craft_state.affix_slots;
        if self.rows.is_empty() {
            return None;
        }
        let mut section = subsection();
        if item.craft_state.cluster.is_none() {
            section = section.child(control_row(
                "Modifier sorting:",
                self.sort.tagged(cx),
                false,
                cx,
            ));
        }
        let groups: Vec<&AffixGroupOption> = self
            .pools
            .iter()
            .flat_map(|pools| pools.prefixes.iter().chain(&pools.suffixes))
            .collect();
        for (index, (row, slot)) in self.rows.iter().zip(slots).enumerate() {
            let label = affix_type_label(slot.affix_type);
            let number = slot_number(slots, index);
            let current = slot.affix_id.as_deref().and_then(|id| {
                groups
                    .iter()
                    .find(|group| group.tiers.iter().any(|tier| tier.id == id))
            });
            let mut affix = div().flex().flex_col().gap(px(3.)).child(control_row(
                format!("{label}:"),
                tagged(
                    format!("affix-{label}-{number}"),
                    row.choice.select().clone(),
                ),
                true,
                cx,
            ));
            if current.is_some_and(|group| has_roll(group)) {
                let later = later_roll_positions(slot).len();
                affix = affix.child(slider_row(
                    if later > 0 { "Roll 1:" } else { "Roll:" },
                    tagged(format!("affix-{label}-{number}-roll"), row.slider.clone()),
                    cx,
                ));
                for (roll, later) in row.later.iter().take(later).enumerate() {
                    affix = affix.child(slider_row(
                        format!("Roll {}:", roll + 2),
                        tagged(
                            format!("affix-{label}-{number}-roll-{}", roll + 2),
                            later.slider.clone(),
                        ),
                        cx,
                    ));
                }
            }
            section = section.child(affix);
        }
        Some(
            section.children(
                self.error
                    .clone()
                    .map(|error| div().text_color(colors::danger()).child(error)),
            ),
        )
    }
}

impl ItemControls {
    /// Puts the affix of group `key` at slider position `position` (the slider of the slot when
    /// `None`) in slot `index`, or empties the slot. `rolls` are the rolls that the slot keeps
    /// ([`slot_patch`]).
    fn set_affix(
        &mut self,
        index: usize,
        key: Option<String>,
        position: Option<f64>,
        rolls: &[f64],
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.affixes.rows.get(index) else {
            return;
        };
        let position = position.unwrap_or_else(|| row.slider.read(cx).value());
        let group = key.and_then(|key| {
            let pools = self.affixes.pools.as_ref()?;
            pools
                .prefixes
                .iter()
                .chain(&pools.suffixes)
                .find(|group| group_key(group) == key)
                .cloned()
        });
        let patch = slot_patch(index, group.as_ref(), position, rolls);
        let item_id = self.item_id;
        self.edit(
            move |session| session.set_item_affix_slot(item_id, &patch),
            cx,
        );
    }

    /// Applies the "Roll:" slider of slot `index` once it is let go at a new position.
    fn commit_affix_roll(&mut self, index: usize, position: f64, cx: &mut Context<Self>) {
        let Some(slot) = self
            .item(cx)
            .and_then(|item| item.craft_state.affix_slots.get(index).cloned())
        else {
            return;
        };
        let key = self.affixes.pools.as_ref().and_then(|pools| {
            let id = slot.affix_id.as_deref()?;
            pools
                .prefixes
                .iter()
                .chain(&pools.suffixes)
                .find(|group| group.tiers.iter().any(|tier| tier.id == id))
                .map(|group| (group_key(group), slot_position(&slot, Some(group))))
        });
        if let Some((key, _)) =
            key.filter(|(_, committed)| (committed - position).abs() > f64::EPSILON)
        {
            self.set_affix(index, Some(key), Some(position), &slot.ranges, cx);
        }
    }

    /// Applies the "Roll N:" slider of roll `roll` (from 0) of slot `index` once it is let go at
    /// a new position.
    fn commit_later_roll(
        &mut self,
        index: usize,
        roll: usize,
        position: f64,
        cx: &mut Context<Self>,
    ) {
        let Some(slot) = self
            .item(cx)
            .and_then(|item| item.craft_state.affix_slots.get(index).cloned())
        else {
            return;
        };
        let committed = later_roll_positions(&slot).get(roll - 1).copied();
        if committed.is_some_and(|committed| (committed - position).abs() > f64::EPSILON) {
            let patch = roll_patch(index, &slot, roll, position);
            let item_id = self.item_id;
            self.edit(
                move |session| session.set_item_affix_slot(item_id, &patch),
                cx,
            );
        }
    }
}

/// A slider of an affix roll, from 0 to [`ROLL_STEPS`].
fn roll_slider(id: String, label: String, cx: &mut Context<ItemControls>) -> Entity<Slider> {
    cx.new(|cx| {
        Slider::new(id, 0., ROLL_STEPS, 1., ROLL_STEPS / 2., cx)
            .width(px(SLIDER_WIDTH))
            .aria_label(label)
    })
}
