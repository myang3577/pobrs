//! The `View Skill Details` card at the top of group 1 (`CalcsTab.lua:44-148`, `PoE` 2
//! `:45-188`): the socket group and its skill choices, the minion rows, the calculation mode, and
//! the effects that apply in that mode.

use gpui::{
    AnyElement, App, Context, ElementId, Entity, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use pob_app::{MinionChoices, PatchField, SkillChoices, SkillChoicesUpdate};
use pob_core::{CalcMode, Game};
use pob_workbench::BuildView;
use pob_workbench::views::calcs_tab::{CALC_MODE_HELP, CALC_MODES, CalcsOptions};
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent};

use super::CalcsTab;

/// Most stages or mines a field takes.
const MAX_COUNT: f64 = 999.0;

/// Text shown by a minion list without spectres.
const NO_SPECTRES: &str = "<No spectres in build>";

/// A view that shows a [`SkillDetails`] and applies what the user picks in it.
pub(crate) trait SkillDetailsHost: Sized + 'static {
    /// Shows the 0-based group `index` without a change of the build.
    fn pick_group(&mut self, index: usize, cx: &mut Context<Self>);
    /// Changes the active skill of the shown group, or a choice of its skill.
    fn edit_skill(
        &mut self,
        active_skill: Option<u32>,
        update: SkillChoicesUpdate,
        cx: &mut Context<Self>,
    );
    /// The controls that the view shows.
    fn skill_details(&self) -> &SkillDetails;
    /// Whether the minion list of the shown skill names item sets.
    fn minion_lists_item_sets(&self, cx: &App) -> bool;

    /// Picks the minion at `index` of the minion list.
    fn pick_minion(&mut self, index: usize, cx: &mut Context<Self>) {
        let item_sets = self.minion_lists_item_sets(cx);
        if let Some(update) = self.skill_details().minion_update(index, item_sets) {
            self.edit_skill(None, update, cx);
        }
    }
    /// Calculates in `mode`.
    fn set_mode(&mut self, mode: CalcMode, cx: &mut Context<Self>);
}

/// The skill groups of the build and the shown group, for the Socket Group and Active Skill
/// lists.
pub(crate) struct GroupSummary {
    labels: Vec<SharedString>,
    index: Option<usize>,
    active_skills: Vec<SharedString>,
    active_skill: u32,
}

impl GroupSummary {
    pub(crate) fn of(build: &BuildView, index: Option<usize>) -> Self {
        let group = index.and_then(|index| build.skills.get(index));
        Self {
            labels: build
                .skills
                .iter()
                .map(|g| g.display_label.clone().into())
                .collect(),
            index: index.filter(|_| group.is_some()),
            active_skills: group.map_or_default(|group| {
                group
                    .active_skills
                    .iter()
                    .map(|skill| skill.clone().into())
                    .collect()
            }),
            active_skill: group.map_or(1, |group| group.main_active_skill_calcs),
        }
    }
}

/// The stateful controls of the card.
pub(crate) struct SkillDetails {
    pub(crate) group: Entity<Select>,
    pub(crate) active_skill: Entity<Select>,
    pub(crate) stat_set: Entity<Select>,
    pub(crate) part: Entity<Select>,
    pub(crate) stages: Entity<NumberField>,
    pub(crate) mines: Entity<NumberField>,
    pub(crate) minion: Entity<Select>,
    pub(crate) minion_skill: Entity<Select>,
    pub(crate) minion_stat_set: Entity<Select>,
    pub(crate) mode: Entity<Select>,
    minion_ids: Vec<String>,
}

fn select<V: 'static>(
    prefix: &str,
    id: &str,
    label: &'static str,
    cx: &mut Context<V>,
) -> Entity<Select> {
    let id = ElementId::Name(format!("{prefix}-{id}").into());
    cx.new(|cx| {
        Select::new(id, Vec::new(), cx)
            .aria_label(label)
            .compact()
            .dim_when_disabled(false)
    })
}

fn count_field<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Entity<NumberField> {
    cx.new(|cx| {
        NumberField::new(None, window, cx)
            .integer()
            .range(0.0, MAX_COUNT)
            .clearable()
            .step_buttons()
            .compact(cx)
    })
}

fn one_based(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(1)
}

fn count_patch(value: Option<f64>) -> PatchField<u32> {
    value.map_or(PatchField::Clear, |value| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "The field rounds and clamps its value to 0..=999."
        )]
        let count = value.round().clamp(0.0, MAX_COUNT) as u32;
        PatchField::Set(count)
    })
}

impl SkillDetails {
    /// The controls of a view `V`, with element ids that start with `prefix` and the accessible
    /// name `mode_label` of the mode list.
    pub(crate) fn new<V: SkillDetailsHost>(
        prefix: &str,
        mode_label: &'static str,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> (Self, Vec<Subscription>) {
        let mode_id = ElementId::Name(format!("{prefix}-mode").into());
        let mode = cx.new(|cx| {
            let entries = CALC_MODES
                .iter()
                .map(|(_, label)| SelectEntry::option(*label))
                .collect();
            Select::new(mode_id, entries, cx)
                .aria_label(mode_label)
                .compact()
        });
        let details = Self {
            group: select(prefix, "socket-group", "Socket Group", cx),
            active_skill: select(prefix, "active-skill", "Active Skill", cx),
            stat_set: select(prefix, "stat-set", "Stat Set", cx),
            part: select(prefix, "skill-part", "Skill Part", cx),
            stages: count_field(window, cx),
            mines: count_field(window, cx),
            minion: select(prefix, "minion", "Minion", cx),
            minion_skill: select(prefix, "minion-skill", "Minion Skill", cx),
            minion_stat_set: select(prefix, "minion-stat-set", "Minion Skill Stat Set", cx),
            mode,
            minion_ids: Vec::new(),
        };
        let subscriptions = details.subscribe(cx);
        (details, subscriptions)
    }

    fn subscribe<V: SkillDetailsHost>(&self, cx: &mut Context<V>) -> Vec<Subscription> {
        let choice = |select: &Entity<Select>,
                      cx: &mut Context<V>,
                      update: fn(u32) -> SkillChoicesUpdate| {
            cx.subscribe(select, move |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    view.edit_skill(None, update(one_based(index)), cx);
                }
            })
        };
        let count = |field: &Entity<NumberField>,
                     cx: &mut Context<V>,
                     update: fn(PatchField<u32>) -> SkillChoicesUpdate| {
            cx.subscribe(field, move |view, _, event, cx| {
                let NumberFieldEvent::Commit(value) = *event;
                view.edit_skill(None, update(count_patch(value)), cx);
            })
        };
        vec![
            cx.subscribe(&self.group, |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    view.pick_group(index, cx);
                }
            }),
            cx.subscribe(&self.active_skill, |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    let update = SkillChoicesUpdate::default();
                    view.edit_skill(Some(one_based(index)), update, cx);
                }
            }),
            choice(&self.stat_set, cx, |stat_set| SkillChoicesUpdate {
                stat_set: Some(stat_set),
                ..SkillChoicesUpdate::default()
            }),
            choice(&self.part, cx, |skill_part| SkillChoicesUpdate {
                skill_part: Some(skill_part),
                ..SkillChoicesUpdate::default()
            }),
            count(&self.stages, cx, |stages| SkillChoicesUpdate {
                stages,
                ..SkillChoicesUpdate::default()
            }),
            count(&self.mines, cx, |mines| SkillChoicesUpdate {
                mines,
                ..SkillChoicesUpdate::default()
            }),
            cx.subscribe(&self.minion, |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    view.pick_minion(index, cx);
                }
            }),
            choice(&self.minion_skill, cx, |minion_skill| SkillChoicesUpdate {
                minion_skill: Some(minion_skill),
                ..SkillChoicesUpdate::default()
            }),
            choice(&self.minion_stat_set, cx, |minion_stat_set| {
                SkillChoicesUpdate {
                    minion_stat_set: Some(minion_stat_set),
                    ..SkillChoicesUpdate::default()
                }
            }),
            cx.subscribe(&self.mode, |view, _, event, cx| {
                if let SelectEvent::Change(index) = *event
                    && let Some(&(mode, _)) = CALC_MODES.get(index)
                {
                    view.set_mode(mode, cx);
                }
            }),
        ]
    }

    /// The change of the choices that picks the minion at `index` of the minion list. `None` for
    /// the empty list. `item_sets` tells whether the list names item sets.
    pub(crate) fn minion_update(
        &self,
        index: usize,
        item_sets: bool,
    ) -> Option<SkillChoicesUpdate> {
        let id = self.minion_ids.get(index)?.clone();
        Some(if item_sets {
            SkillChoicesUpdate {
                minion_item_set: Some(id.parse().ok()?),
                ..SkillChoicesUpdate::default()
            }
        } else {
            SkillChoicesUpdate {
                minion: Some(id),
                ..SkillChoicesUpdate::default()
            }
        })
    }

    /// Shows the groups, the shown group, its `choices`, and `options` in the controls.
    pub(crate) fn sync(
        &mut self,
        groups: &GroupSummary,
        choices: Option<&SkillChoices>,
        options: CalcsOptions,
        cx: &mut App,
    ) {
        let labels: Vec<SharedString> = if groups.labels.is_empty() {
            vec!["<No skills added yet>".into()]
        } else {
            groups.labels.clone()
        };
        let selected = Some(groups.index.unwrap_or(0));
        set_select(&self.group, &labels, selected, groups.labels.is_empty(), cx);
        if groups.index.is_some() {
            let selected = clamped_choice(groups.active_skill, groups.active_skills.len());
            let single = groups.active_skills.len() <= 1;
            set_select(
                &self.active_skill,
                &groups.active_skills,
                selected,
                single,
                cx,
            );
        }
        let mode = CALC_MODES
            .iter()
            .position(|(mode, _)| *mode == options.mode);
        self.mode
            .update(cx, |select, cx| select.set_selected(mode, cx));
        let Some(choices) = choices else {
            self.minion_ids.clear();
            return;
        };
        let single_set = choices.stat_sets.len() <= 1;
        set_indexed(
            &self.stat_set,
            &choices.stat_sets,
            choices.stat_set,
            single_set,
            cx,
        );
        set_indexed(&self.part, &choices.parts, choices.part, false, cx);
        set_count(&self.stages, choices.stages.map(f64::from), cx);
        let mines = choices.mines.filter(|&mines| mines > 0).map(f64::from);
        set_count(&self.mines, mines, cx);
        if let Some(minion) = &choices.minion {
            self.sync_minion(minion, cx);
        } else {
            self.minion_ids.clear();
        }
    }

    fn sync_minion(&mut self, minion: &MinionChoices, cx: &mut App) {
        self.minion_ids = minion
            .options
            .iter()
            .map(|option| option.id.clone())
            .collect();
        let labels: Vec<SharedString> = if minion.options.is_empty() {
            vec![NO_SPECTRES.into()]
        } else {
            minion
                .options
                .iter()
                .map(|option| option.name.clone().into())
                .collect()
        };
        let selected = minion
            .selected
            .as_deref()
            .and_then(|id| self.minion_ids.iter().position(|option| option == id))
            .or(Some(0));
        set_select(
            &self.minion,
            &labels,
            selected,
            minion.options.len() <= 1,
            cx,
        );
        set_indexed(
            &self.minion_skill,
            &minion.skills,
            minion.skill,
            minion.skills.len() <= 1,
            cx,
        );
        set_indexed(
            &self.minion_stat_set,
            &minion.stat_sets,
            minion.stat_set,
            minion.stat_sets.len() <= 1,
            cx,
        );
    }
}

fn clamped_choice(one_based: u32, count: usize) -> Option<usize> {
    (count > 0).then(|| usize::try_from(one_based).unwrap_or(1).clamp(1, count) - 1)
}

fn set_select(
    select: &Entity<Select>,
    labels: &[SharedString],
    selected: Option<usize>,
    disabled: bool,
    cx: &mut App,
) {
    let entries: Vec<SelectEntry> = labels.iter().cloned().map(SelectEntry::option).collect();
    select.update(cx, |select, cx| {
        select.set_entries(entries, cx);
        select.set_selected(selected, cx);
        select.set_disabled(disabled, cx);
    });
}

fn set_indexed(
    select: &Entity<Select>,
    labels: &[String],
    one_based: u32,
    disabled: bool,
    cx: &mut App,
) {
    let labels: Vec<SharedString> = labels.iter().map(|label| label.clone().into()).collect();
    let selected = clamped_choice(one_based, labels.len());
    set_select(select, &labels, selected, disabled, cx);
}

fn set_count(field: &Entity<NumberField>, value: Option<f64>, cx: &mut App) {
    if field.read(cx).value() != value {
        field.update(cx, |field, cx| field.set_value(value, cx));
    }
}

impl SkillDetailsHost for CalcsTab {
    fn pick_group(&mut self, index: usize, cx: &mut Context<Self>) {
        self.show_group(index, cx);
    }

    fn edit_skill(
        &mut self,
        active_skill: Option<u32>,
        update: SkillChoicesUpdate,
        cx: &mut Context<Self>,
    ) {
        let Some(group_index) = self.group_index(cx) else {
            return;
        };
        self.store.update(cx, |store, cx| {
            store.run_edit(
                move |workbench| {
                    workbench.update_calcs_skill_choices(group_index, active_skill, &update)
                },
                cx,
            );
        });
    }

    fn skill_details(&self) -> &SkillDetails {
        &self.details
    }

    fn minion_lists_item_sets(&self, cx: &App) -> bool {
        self.minion_uses_item_sets(cx)
    }

    fn set_mode(&mut self, mode: CalcMode, cx: &mut Context<Self>) {
        let options = CalcsOptions {
            mode,
            ..self.options
        };
        self.set_options(options, cx);
    }
}

/// Whether the `PoE` 2 rows of a stat set list show.
pub(crate) fn shows_stat_sets(game: Game, sets: &[String]) -> bool {
    game == Game::Poe2 && !sets.is_empty()
}

/// The mode drop-down with its help as a tooltip.
pub(crate) fn mode_control(mode: &Entity<Select>) -> AnyElement {
    div()
        .id("calcs-mode-help")
        .w(px(120.))
        .tooltip(|_, cx| {
            cx.new(|_| crate::header::point_summary::TextTooltip(CALC_MODE_HELP.into()))
                .into()
        })
        .child(mode.clone())
        .into_any_element()
}
