//! The items of an item set that a minion wears, in the tooltip of the minion drop-down
//! (`Build.lua:465-471`).

use gpui::{AnyElement, App};
use pob_build::{MinionChoices, MinionSource};
use pob_session::BuildView;
use rubigo::Select;

use super::target::MainSkillTarget;
use crate::widgets::sets::render_item_set_tooltip;

/// `select` with the items of the item set of an option, and of the selected option while the
/// list is closed, when the minion options are item sets.
pub(super) fn with_item_set_tooltip(select: Select, target: MainSkillTarget) -> Select {
    select
        .closed_tooltip(true)
        .option_tooltip(move |index, _, cx| {
            let cx: &App = cx;
            minion_item_set_tooltip(target.build(cx)?, index, cx)
        })
}

/// The tooltip of the option `index` of the minion drop-down of `build`. `None` when the options
/// are not item sets, or when the set has no items.
fn minion_item_set_tooltip(build: &BuildView, index: usize, cx: &App) -> Option<AnyElement> {
    let minion = build.skill_choices.as_ref()?.minion.as_ref()?;
    render_item_set_tooltip(build, item_set_id(minion, index)?, cx)
}

/// The item set of the option `index` of `minion`. `None` when the options are not item sets.
fn item_set_id(minion: &MinionChoices, index: usize) -> Option<u32> {
    if minion.source != MinionSource::ItemSets {
        return None;
    }
    minion.options.get(index)?.id.parse().ok()
}

#[cfg(test)]
mod tests {
    use pob_build::{MinionChoices, MinionOption, MinionSource};

    use super::item_set_id;

    fn choices(source: MinionSource, ids: &[&str]) -> MinionChoices {
        MinionChoices {
            source,
            options: ids
                .iter()
                .map(|id| MinionOption {
                    id: (*id).to_owned(),
                    name: (*id).to_owned(),
                })
                .collect(),
            selected: None,
            skills: Vec::new(),
            skill: 1,
            stat_sets: Vec::new(),
            stat_set: 1,
        }
    }

    #[test]
    fn only_item_set_options_have_an_item_set() {
        let sets = choices(MinionSource::ItemSets, &["1", "4"]);
        assert_eq!(item_set_id(&sets, 1), Some(4));
        assert_eq!(item_set_id(&sets, 2), None);
        let minions = choices(MinionSource::Skill, &["1"]);
        assert_eq!(item_set_id(&minions, 0), None);
    }
}
