//! The `View Skill Details` card at the top of group 1 (`CalcsTab.lua:44-148`, `PoE` 2
//! `:45-188`): the socket group and its skill choices, the minion rows, the calculation mode, and
//! the effects that apply in that mode.

use gpui::{AnyElement, Context, Entity, SharedString, Subscription, Window, div, prelude::*, px};
use pob_app::{MinionChoices, PatchField, SkillChoices, SkillChoicesUpdate};
use pob_core::Game;
use pob_workbench::BuildView;
use pob_workbench::views::calcs_tab::{CALC_MODE_HELP, CALC_MODES, CalcsOptions};
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent};

use super::CalcsTab;

/// Most stages or mines a field takes.
const MAX_COUNT: f64 = 999.0;

/// Text shown by a minion list without spectres.
const NO_SPECTRES: &str = "<No spectres in build>";

/// The skill groups of the build and the shown group, for the Socket Group and Active Skill
/// lists.
pub(super) struct GroupSummary {
    labels: Vec<SharedString>,
    index: Option<usize>,
    active_skills: Vec<SharedString>,
    active_skill: u32,
}

impl GroupSummary {
    pub(super) fn of(build: &BuildView, index: Option<usize>) -> Self {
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
pub(super) struct SkillDetails {
    pub(super) group: Entity<Select>,
    pub(super) active_skill: Entity<Select>,
    pub(super) stat_set: Entity<Select>,
    pub(super) part: Entity<Select>,
    pub(super) stages: Entity<NumberField>,
    pub(super) mines: Entity<NumberField>,
    pub(super) minion: Entity<Select>,
    pub(super) minion_skill: Entity<Select>,
    pub(super) minion_stat_set: Entity<Select>,
    pub(super) mode: Entity<Select>,
    minion_ids: Vec<String>,
}

fn select(id: &'static str, label: &'static str, cx: &mut Context<CalcsTab>) -> Entity<Select> {
    cx.new(|cx| {
        Select::new(id, Vec::new(), cx)
            .aria_label(label)
            .compact()
            .dim_when_disabled(false)
    })
}

fn count_field(window: &mut Window, cx: &mut Context<CalcsTab>) -> Entity<NumberField> {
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
    pub(super) fn new(
        window: &mut Window,
        cx: &mut Context<CalcsTab>,
    ) -> (Self, Vec<Subscription>) {
        let mode = cx.new(|cx| {
            let entries = CALC_MODES
                .iter()
                .map(|(_, label)| SelectEntry::option(*label))
                .collect();
            Select::new("calcs-mode", entries, cx)
                .aria_label("Calculation Mode")
                .compact()
        });
        let details = Self {
            group: select("calcs-socket-group", "Socket Group", cx),
            active_skill: select("calcs-active-skill", "Active Skill", cx),
            stat_set: select("calcs-stat-set", "Stat Set", cx),
            part: select("calcs-skill-part", "Skill Part", cx),
            stages: count_field(window, cx),
            mines: count_field(window, cx),
            minion: select("calcs-minion", "Minion", cx),
            minion_skill: select("calcs-minion-skill", "Minion Skill", cx),
            minion_stat_set: select("calcs-minion-stat-set", "Minion Skill Stat Set", cx),
            mode,
            minion_ids: Vec::new(),
        };
        let subscriptions = details.subscribe(cx);
        (details, subscriptions)
    }

    fn subscribe(&self, cx: &mut Context<CalcsTab>) -> Vec<Subscription> {
        let choice = |select: &Entity<Select>,
                      cx: &mut Context<CalcsTab>,
                      update: fn(u32) -> SkillChoicesUpdate| {
            cx.subscribe(select, move |tab, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    tab.update_choices(update(one_based(index)), cx);
                }
            })
        };
        let count = |field: &Entity<NumberField>,
                     cx: &mut Context<CalcsTab>,
                     update: fn(PatchField<u32>) -> SkillChoicesUpdate| {
            cx.subscribe(field, move |tab, _, event, cx| {
                let NumberFieldEvent::Commit(value) = *event;
                tab.update_choices(update(count_patch(value)), cx);
            })
        };
        vec![
            cx.subscribe(&self.group, |tab, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    tab.pick_group(index, cx);
                }
            }),
            cx.subscribe(&self.active_skill, |tab, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    tab.set_active_skill(one_based(index), cx);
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
            cx.subscribe(&self.minion, |tab, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    tab.pick_minion(index, cx);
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
            cx.subscribe(&self.mode, |tab, _, event, cx| {
                if let SelectEvent::Change(index) = *event
                    && let Some(&(mode, _)) = CALC_MODES.get(index)
                {
                    let options = CalcsOptions {
                        mode,
                        ..tab.options
                    };
                    tab.set_options(options, cx);
                }
            }),
        ]
    }

    /// The id of the minion at `index` in the minion list. `None` for the empty list.
    pub(super) fn minion_id(&self, index: usize) -> Option<&str> {
        self.minion_ids.get(index).map(String::as_str)
    }

    /// Shows the groups, the shown group, its `choices`, and `options` in the controls.
    pub(super) fn sync(
        &mut self,
        groups: &GroupSummary,
        choices: Option<&SkillChoices>,
        options: CalcsOptions,
        cx: &mut gpui::App,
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

    fn sync_minion(&mut self, minion: &MinionChoices, cx: &mut gpui::App) {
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
    cx: &mut gpui::App,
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
    cx: &mut gpui::App,
) {
    let labels: Vec<SharedString> = labels.iter().map(|label| label.clone().into()).collect();
    let selected = clamped_choice(one_based, labels.len());
    set_select(select, &labels, selected, disabled, cx);
}

fn set_count(field: &Entity<NumberField>, value: Option<f64>, cx: &mut gpui::App) {
    if field.read(cx).value() != value {
        field.update(cx, |field, cx| field.set_value(value, cx));
    }
}

impl CalcsTab {
    /// Changes a choice of the skill of the shown group.
    pub(super) fn update_choices(&mut self, update: SkillChoicesUpdate, cx: &mut Context<Self>) {
        self.edit_skill(None, update, cx);
    }

    fn set_active_skill(&mut self, active_skill: u32, cx: &mut Context<Self>) {
        self.edit_skill(Some(active_skill), SkillChoicesUpdate::default(), cx);
    }

    /// Changes the active skill of the shown group, or a choice of its skill.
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

    fn pick_minion(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.details.minion_id(index).map(str::to_owned) else {
            return;
        };
        let item_sets = self.minion_uses_item_sets(cx);
        let update = if item_sets {
            let Ok(set) = id.parse() else {
                return;
            };
            SkillChoicesUpdate {
                minion_item_set: Some(set),
                ..SkillChoicesUpdate::default()
            }
        } else {
            SkillChoicesUpdate {
                minion: Some(id),
                ..SkillChoicesUpdate::default()
            }
        };
        self.update_choices(update, cx);
    }
}

/// Whether the `PoE` 2 rows of a stat set list show.
pub(super) fn shows_stat_sets(game: Game, sets: &[String]) -> bool {
    game == Game::Poe2 && !sets.is_empty()
}

/// The mode drop-down with its help as a tooltip.
pub(super) fn mode_control(mode: &Entity<Select>) -> AnyElement {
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
