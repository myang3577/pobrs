//! Main skill group and active-skill choice controls at the top of the sidebar.

mod minion_tooltip;
mod render;
mod subscriptions;
mod target;

use gpui::{
    Context, Entity, IntoElement, SharedString, Subscription, Task, Window, deferred, div,
    prelude::*, px,
};
use pob_build::{
    GroupGemStates, MinionChoices, MinionSource, MonsterLibrary, SkillChoices, SkillChoicesUpdate,
};
use pob_data_gen::item_art::ItemArtManifest;
use pob_session::BuildView;
use pob_session::views::one_based_index;
use pob_session::views::skill_views::SkillGroupView;
use rubigo::{NumberField, OptionIcon, Select, SelectEntry, SelectOption, Theme, layers};

use minion_tooltip::with_item_set_tooltip;
use render::render_minion_section;
use subscriptions::{SkillControlRefs, subscribe_all};

use crate::assets::item_art::{base_art_path, item_art_cache};
pub(crate) use target::{MainSkillNames, MainSkillTarget};

use super::group_tooltip::{GroupTooltipLine, group_tooltip_lines, render_group_tooltip};

pub(super) const MAX_COUNT: f64 = 999.0;

struct TooltipCache {
    group_index: usize,
    revision: u64,
    lines: Vec<GroupTooltipLine>,
}

/// Manages the main skill drop-down and its skill-choice controls (active skill, stat set, part,
/// stages, mines, and minion choices).
pub(crate) struct MainSkillControls {
    pub(super) target: MainSkillTarget,
    pub(crate) group_select: Entity<Select>,
    pub(crate) group_count: usize,
    pub(crate) active_skill_select: Entity<Select>,
    pub(crate) active_skill_count: usize,
    pub(crate) stat_set_select: Entity<Select>,
    pub(crate) stat_set_count: usize,
    pub(crate) part_select: Entity<Select>,
    pub(crate) part_count: usize,
    pub(crate) stages_field: Entity<NumberField>,
    pub(crate) mines_field: Entity<NumberField>,
    pub(crate) minion_select: Entity<Select>,
    minion_ids: Vec<String>,
    pub(crate) minion_skill_select: Entity<Select>,
    pub(crate) minion_skill_count: usize,
    pub(crate) minion_stat_set_select: Entity<Select>,
    pub(crate) minion_stat_set_count: usize,
    hovered_group: bool,
    tooltip_revision: u64,
    tooltip_cache: Option<TooltipCache>,
    tooltip_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl MainSkillControls {
    /// The controls of the main skill of `target`, with the IDs and the accessible names of
    /// `names`.
    pub(crate) fn new<V: 'static>(
        target: MainSkillTarget,
        names: MainSkillNames,
        window: &mut Window,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> Self {
        let new_select = |suffix: &str, label: String, cx: &mut Context<Select>| {
            let id = SharedString::from(format!("{}-{suffix}", names.id));
            let select = Select::new(id, Vec::new(), cx).aria_label(label).compact();
            match names.fit_lists {
                Some(max) => select.fit_widest_option(px(max)),
                None => select,
            }
        };
        let select = |suffix: &str, label: String, cx: &mut Context<V>| {
            cx.new(|cx| new_select(suffix, label, cx))
        };
        let choice = |suffix: &str| format!("{} {suffix}", names.choices);
        let art_cache = item_art_cache(cx);
        let group_select = cx
            .new(|cx| new_select("main-skill", names.group.to_owned(), cx).image_cache(art_cache));
        let active_skill_select = select("active-skill", names.active_skill.to_owned(), cx);
        let stat_set_select = select("stat-set", choice("stat set"), cx);
        let part_select = select("part", choice("part"), cx);
        let stages_field = new_count_field(window, cx);
        let mines_field = new_count_field(window, cx);
        let minion_select = cx.new(|cx| {
            let select = new_select("minion", choice("minion"), cx);
            with_item_set_tooltip(select, target.clone())
        });
        let minion_skill_select = select("minion-skill", choice("minion skill"), cx);
        let minion_stat_set_select = select("minion-stat-set", choice("minion stat set"), cx);

        let subscriptions = subscribe_all(
            &SkillControlRefs {
                group: &group_select,
                active_skill: &active_skill_select,
                stat_set: &stat_set_select,
                part: &part_select,
                stages: &stages_field,
                mines: &mines_field,
                minion: &minion_select,
                minion_skill: &minion_skill_select,
                minion_stat_set: &minion_stat_set_select,
            },
            cx,
            get,
        );

        Self {
            target,
            group_select,
            group_count: 0,
            active_skill_select,
            active_skill_count: 0,
            stat_set_select,
            stat_set_count: 0,
            part_select,
            part_count: 0,
            stages_field,
            mines_field,
            minion_select,
            minion_ids: Vec::new(),
            minion_skill_select,
            minion_skill_count: 0,
            minion_stat_set_select,
            minion_stat_set_count: 0,
            hovered_group: false,
            tooltip_revision: 0,
            tooltip_cache: None,
            tooltip_task: None,
            _subscriptions: subscriptions,
        }
    }

    /// The build whose main skill the controls show.
    pub(crate) fn target_build<'a>(&self, cx: &'a gpui::App) -> Option<&'a BuildView> {
        self.target.build(cx)
    }

    pub(super) fn update_choices(&self, choices: SkillChoicesUpdate, cx: &mut gpui::App) {
        self.target.update_choices(choices, cx);
    }

    pub(super) fn select_minion(&self, index: usize, cx: &mut gpui::App) {
        let Some(id) = self.minion_ids.get(index).cloned() else {
            return;
        };
        let is_item_sets = self
            .target
            .build(cx)
            .and_then(|b| b.skill_choices.as_ref())
            .and_then(|c| c.minion.as_ref())
            .is_some_and(|m| m.source == MinionSource::ItemSets);
        let update = if is_item_sets {
            let Ok(set_id) = id.parse::<u32>() else {
                return;
            };
            SkillChoicesUpdate {
                minion_item_set: Some(set_id),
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

    pub(crate) fn sync(&mut self, build: Option<&BuildView>, revision: u64, cx: &mut gpui::App) {
        if self.tooltip_revision != revision {
            self.tooltip_revision = revision;
            self.tooltip_cache = None;
            self.tooltip_task = None;
        }

        let Some(build) = build else {
            self.group_count = 0;
            return;
        };

        self.group_count = build.skills.len();
        let art = self.target.art(cx);
        let group_entries: Vec<SelectEntry> = if build.skills.is_empty() {
            vec![SelectEntry::option("<No skills added yet>")]
        } else {
            build
                .skills
                .iter()
                .map(|group| {
                    let mut option = SelectOption::new(group.display_label.clone());
                    option.icon = main_gem_art(group, art.as_deref()).map(OptionIcon::Asset);
                    SelectEntry::Option(option)
                })
                .collect()
        };
        let group_index = build.main_group_index();
        self.group_select.update(cx, |select, cx| {
            select.set_entries(group_entries, cx);
            select.set_selected(Some(group_index.unwrap_or(0)), cx);
        });

        if let Some(group) = group_index.and_then(|idx| build.skills.get(idx)) {
            self.active_skill_count = group.active_skills.len();
            sync_indexed_select(
                &self.active_skill_select,
                &group.active_skills,
                group.main_active_skill,
                true,
                cx,
            );
        } else {
            self.active_skill_count = 0;
        }

        if let Some(choices) = &build.skill_choices {
            self.sync_skill_choices(choices, cx);
        } else {
            self.clear_skill_choices();
        }
    }

    fn clear_skill_choices(&mut self) {
        self.stat_set_count = 0;
        self.part_count = 0;
        self.minion_ids.clear();
        self.minion_skill_count = 0;
        self.minion_stat_set_count = 0;
    }

    fn sync_skill_choices(&mut self, choices: &SkillChoices, cx: &mut gpui::App) {
        self.stat_set_count = choices.stat_sets.len();
        if !choices.stat_sets.is_empty() {
            sync_indexed_select(
                &self.stat_set_select,
                &choices.stat_sets,
                choices.stat_set,
                true,
                cx,
            );
        }

        self.part_count = choices.parts.len();
        if choices.parts.len() > 1 {
            sync_indexed_select(&self.part_select, &choices.parts, choices.part, false, cx);
        }

        if let Some(stages) = choices.stages {
            sync_number_field(&self.stages_field, Some(f64::from(stages)), cx);
        }
        if let Some(mines) = choices.mines {
            let val = (mines > 0).then(|| f64::from(mines));
            sync_number_field(&self.mines_field, val, cx);
        }

        if let Some(minion) = &choices.minion {
            self.sync_minion_choices(minion, cx);
        } else {
            self.minion_ids.clear();
            self.minion_skill_count = 0;
            self.minion_stat_set_count = 0;
        }
    }

    fn sync_minion_choices(&mut self, minion: &MinionChoices, cx: &mut gpui::App) {
        let (entries, ids) = if minion.options.is_empty() {
            (
                vec![SelectEntry::option("<No spectres in build>")],
                Vec::new(),
            )
        } else {
            let entries = minion
                .options
                .iter()
                .map(|opt| SelectEntry::option(opt.name.clone()))
                .collect();
            let ids = minion.options.iter().map(|opt| opt.id.clone()).collect();
            (entries, ids)
        };
        let selected = minion
            .selected
            .as_deref()
            .and_then(|sel| ids.iter().position(|id| id == sel))
            .or(Some(0));
        self.minion_ids = ids;
        self.minion_select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(selected, cx);
            select.set_disabled(minion.options.len() <= 1, cx);
        });

        self.minion_skill_count = minion.skills.len();
        if !minion.skills.is_empty() {
            sync_indexed_select(
                &self.minion_skill_select,
                &minion.skills,
                minion.skill,
                true,
                cx,
            );
        }

        self.minion_stat_set_count = minion.stat_sets.len();
        if !minion.skills.is_empty() && !minion.stat_sets.is_empty() {
            sync_indexed_select(
                &self.minion_stat_set_select,
                &minion.stat_sets,
                minion.stat_set,
                true,
                cx,
            );
        }
    }

    pub(super) fn set_hovered<V: 'static>(
        &mut self,
        hovered: bool,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) {
        if self.hovered_group == hovered {
            return;
        }
        self.hovered_group = hovered;
        if !hovered {
            self.tooltip_task = None;
            cx.notify();
            return;
        }
        // Only the sidebar shows the tooltip of the main skill group.
        let MainSkillTarget::Active(session) = self.target.clone() else {
            return;
        };
        let (group_index, group, revision) = {
            let session = session.read(cx);
            let Some(build) = session.build() else {
                return;
            };
            let Some(group_index) = build.main_group_index() else {
                return;
            };
            let Some(group) = build.skills.get(group_index).cloned() else {
                return;
            };
            (group_index, group, session.build_revision())
        };

        if self
            .tooltip_cache
            .as_ref()
            .is_some_and(|c| c.group_index == group_index && c.revision == revision)
        {
            cx.notify();
            return;
        }

        self.tooltip_revision = revision;
        let query = session.read(cx).query(
            move |session| session.skill_group_gem_states(group_index),
            cx,
        );
        let task = cx.spawn(async move |this, cx| {
            let result: Result<GroupGemStates, _> = query.await;
            let _ = this.update(cx, |view, cx| {
                let controls = get(view);
                if session.read(cx).build_revision() != revision
                    || controls.tooltip_revision != revision
                {
                    return;
                }
                if let Ok(states) = result {
                    let lines = group_tooltip_lines(&group, &states);
                    controls.tooltip_cache = Some(TooltipCache {
                        group_index,
                        revision,
                        lines,
                    });
                    cx.notify();
                }
            });
        });
        self.tooltip_task = Some(task);
        cx.notify();
    }

    pub(super) fn render<V: 'static>(
        &self,
        build: &BuildView,
        cx: &Context<V>,
        get: fn(&mut V) -> &mut Self,
        on_open_library: fn(MonsterLibrary, &mut Context<V>),
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let show_tooltip = self.hovered_group
            && !self.group_select.read(cx).is_open()
            && self.tooltip_cache.as_ref().is_some_and(|cache| {
                cache.revision == self.tooltip_revision && !cache.lines.is_empty()
            });
        let tooltip_lines = show_tooltip
            .then(|| self.tooltip_cache.as_ref().map(|cache| cache.lines.clone()))
            .flatten();

        let choices = build.skill_choices.as_ref();
        let show_stages = choices.is_some_and(|c| c.stages.is_some());
        let show_mines = choices.is_some_and(|c| c.mines.is_some());
        let minion_section =
            choices.and_then(|c| render_minion_section(self, c, cx, on_open_library));

        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .id("sidebar-main-skill-box")
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .on_hover(cx.listener(move |view, hovered, _, cx| {
                        get(view).set_hovered(*hovered, cx, get);
                    }))
                    .child(self.group_select.clone())
                    .when_some(tooltip_lines, |box_el, lines| {
                        box_el.child(
                            deferred(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(px(292.))
                                    .child(render_group_tooltip(&lines, cx)),
                            )
                            .with_priority(layers::TOOLTIP),
                        )
                    }),
            )
            .when(self.active_skill_count > 1, |el| {
                el.child(self.active_skill_select.clone())
            })
            .when(self.stat_set_count > 0, |el| {
                el.child(self.stat_set_select.clone())
            })
            .when(self.part_count > 1, |el| el.child(self.part_select.clone()))
            .when(show_stages, |el| {
                el.child(render_count_row("Stages:", &self.stages_field, theme))
            })
            .when(show_mines, |el| {
                el.child(render_count_row("Active Mines:", &self.mines_field, theme))
            })
            .when_some(minion_section, ParentElement::child)
    }
}

fn new_count_field<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Entity<NumberField> {
    cx.new(|cx| {
        NumberField::new(None, window, cx)
            .integer()
            .range(0.0, MAX_COUNT)
            .clearable()
            .compact(cx)
    })
}

fn sync_indexed_select(
    select: &Entity<Select>,
    labels: &[String],
    one_based: u32,
    disable_when_single: bool,
    cx: &mut gpui::App,
) {
    let entries = labels.iter().cloned().map(SelectEntry::option).collect();
    let idx = one_based_index(one_based, labels.len());
    select.update(cx, |s, cx| {
        s.set_entries(entries, cx);
        s.set_selected((!labels.is_empty()).then_some(idx), cx);
        if disable_when_single {
            s.set_disabled(labels.len() <= 1, cx);
        }
    });
}

fn sync_number_field(field: &Entity<NumberField>, value: Option<f64>, cx: &mut gpui::App) {
    if field.read(cx).value() != value {
        field.update(cx, |f, cx| f.set_value(value, cx));
    }
}

fn render_count_row(
    label: &'static str,
    field: &Entity<NumberField>,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .text_size(theme.text.compact)
        .child(div().text_color(theme.colors.text_muted).child(label))
        .child(div().w(px(72.)).child(field.clone()))
}

/// The art of the gem of the main active skill of `group`.
fn main_gem_art(group: &SkillGroupView, art: Option<&ItemArtManifest>) -> Option<SharedString> {
    let index = one_based_index(group.main_active_skill, group.active_skill_gems.len());
    let gem = group.gems.get(*group.active_skill_gems.get(index)?)?;
    base_art_path(art?, gem.base_id.as_deref()?)
}

/// The display name of the main active skill of the main skill group, as the active skill
/// select shows it. `None` when the group has no active skill.
pub(crate) fn main_skill_name(build: &BuildView) -> Option<&str> {
    let group = build.skills.get(build.main_group_index()?)?;
    let index = one_based_index(group.main_active_skill, group.active_skills.len());
    group.active_skills.get(index).map(String::as_str)
}
