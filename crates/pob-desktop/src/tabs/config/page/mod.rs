//! The groups of options that a frame draws: the check boxes as tiles, the other options as rows.

pub(super) mod columns;
pub(super) mod reveal;

use std::collections::{HashMap, HashSet};

use pob_build::ConfigSectionView;
use pob_data_gen::game_data::ConfigOptionKind;
use pob_session::BuildView;
use pob_session::views::config_tab::effect::EffectTarget;
use pob_session::views::config_tab::selected_boss_preset;
use pob_session::views::config_tab::visible::visible_options;
use rubigo::IconName;

use super::row::OptionModel;
use super::subject::{Subject, icon_of, subject_of, tile_of_count};

/// An option with its icon, and for a check box the count of its stacks.
pub(super) struct Entry {
    pub(super) option: OptionModel,
    pub(super) icon: IconName,
    /// The count that the tile of a check box shows.
    pub(super) count: Option<OptionModel>,
}

impl Entry {
    fn options(&self) -> impl Iterator<Item = &OptionModel> {
        std::iter::once(&self.option).chain(&self.count)
    }

    /// Whether the option or its count differs from its default.
    pub(super) fn is_changed(&self) -> bool {
        self.options().any(|option| option.value.changed)
    }

    /// The IDs of the options that a reset of the option with `id` changes. A reset of a check
    /// box also resets its count.
    pub(super) fn resettable(&self, id: &str) -> Vec<String> {
        self.options()
            .filter(|option| option.is_resettable())
            .filter(|option| self.option.option.id == id || option.option.id == id)
            .map(|option| option.option.id.clone())
            .collect()
    }
}

/// Related options below one heading.
pub(super) struct Block {
    pub(super) heading: Option<String>,
    pub(super) tiles: Vec<Entry>,
    pub(super) rows: Vec<Entry>,
}

/// The options about one subject.
pub(super) struct Group {
    pub(super) subject: Subject,
    pub(super) blocks: Vec<Block>,
}

impl Group {
    fn block(&mut self, heading: Option<&str>) -> &mut Block {
        let index = self
            .blocks
            .iter()
            .position(|block| block.heading.as_deref() == heading)
            .unwrap_or_else(|| {
                self.blocks.push(Block {
                    heading: heading.map(ToOwned::to_owned),
                    tiles: Vec::new(),
                    rows: Vec::new(),
                });
                self.blocks.len() - 1
            });
        &mut self.blocks[index]
    }

    fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.blocks
            .iter()
            .flat_map(|block| block.tiles.iter().chain(&block.rows))
    }

    /// Every option, also the counts of the tiles, in display order.
    pub(super) fn options(&self) -> impl Iterator<Item = &OptionModel> {
        self.entries().flat_map(Entry::options)
    }
}

/// The groups in the order of their panels.
#[derive(Default)]
pub(super) struct Page {
    pub(super) groups: Vec<Group>,
}

impl Page {
    /// The options that show for `query` and Show All. The custom modifiers always show.
    pub(super) fn new(
        sections: &[ConfigSectionView],
        build: &BuildView,
        query: &str,
        show_all: bool,
    ) -> Self {
        let preset = selected_boss_preset(sections, build);
        let visible = visible_options(sections, build, query, show_all);
        let checks: HashSet<String> = visible
            .iter()
            .filter(|visible| visible.row.option.kind == ConfigOptionKind::Check)
            .map(|visible| visible.row.option.name.clone())
            .collect();
        let mut counts: HashMap<&str, OptionModel> = HashMap::new();
        let mut page = Self::default();
        page.group(Subject::CustomModifiers);
        let mut placed = Vec::new();
        for visible in visible {
            let (section, heading) = (visible.section, visible.heading);
            let option = OptionModel::new(visible.row, visible.invalid, preset, build);
            match tile_of_count(&option.option.name).filter(|tile| checks.contains(*tile)) {
                Some(tile) => {
                    counts.insert(tile, option);
                }
                None => placed.push((section, heading, option)),
            }
        }
        for (section, heading, option) in placed {
            let name = option.option.name.as_str();
            let entry = Entry {
                icon: icon_of(section, name),
                count: counts.remove(name),
                option,
            };
            let block = page
                .group(subject_of(section, &entry.option.option.name))
                .block(heading);
            if entry.option.option.kind == ConfigOptionKind::Check {
                block.tiles.push(entry);
            } else {
                block.rows.push(entry);
            }
        }
        page.groups.sort_by_key(|group| group.subject);
        page
    }

    fn group(&mut self, subject: Subject) -> &mut Group {
        let index = self
            .groups
            .iter()
            .position(|group| group.subject == subject)
            .unwrap_or_else(|| {
                self.groups.push(Group {
                    subject,
                    blocks: Vec::new(),
                });
                self.groups.len() - 1
            });
        &mut self.groups[index]
    }

    /// The options with their subjects, in display order.
    pub(super) fn entries(&self) -> impl Iterator<Item = (Subject, &Entry)> {
        self.groups
            .iter()
            .flat_map(|group| group.entries().map(|entry| (group.subject, entry)))
    }

    /// Every option, also the counts of the tiles, in display order.
    pub(super) fn options(&self) -> impl Iterator<Item = &OptionModel> {
        self.groups.iter().flat_map(Group::options)
    }

    /// The option with `id`.
    pub(super) fn find(&self, id: &str) -> Option<&OptionModel> {
        self.options().find(|option| option.option.id == id)
    }

    /// The subject and the tile or the row that shows the option with `id`.
    pub(super) fn entry_of(&self, id: &str) -> Option<(Subject, &Entry)> {
        self.entries()
            .find(|(_, entry)| entry.options().any(|option| option.option.id == id))
    }

    /// The check boxes with an effect to calculate, in display order.
    pub(super) fn effect_targets(&self) -> Vec<EffectTarget> {
        self.options()
            .filter(|option| option.option.kind == ConfigOptionKind::Check && !option.invalid)
            .map(|option| EffectTarget {
                id: option.option.id.clone(),
                on: option.is_on(),
            })
            .collect()
    }
}
