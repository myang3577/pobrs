//! Messages of the main skill at the top of the sidebar (`Build.lua` `RefreshStatList`).

use pob_core::SkillState;

/// Length in bytes above which a message breaks into lines at each `:`.
const MAX_LINE_LEN: usize = 40;

/// Messages about the skill of an actor (`infoMessage` and `infoMessage2`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillMessages {
    /// Lines of `infoMessage`. Empty when the skill has no message.
    pub lines: Vec<String>,
    /// `infoMessage2`, which shows in grey after the lines. Upstream shows it only with
    /// `infoMessage`.
    pub detail: Option<String>,
}

impl SkillMessages {
    /// The messages of the skill `skill`.
    #[must_use]
    pub fn of(skill: &SkillState) -> Self {
        let Some(message) = &skill.info_message else {
            return Self::default();
        };
        let lines = if message.len() > MAX_LINE_LEN {
            message
                .split(':')
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect()
        } else {
            vec![message.clone()]
        };
        Self {
            lines,
            detail: skill.info_message2.clone(),
        }
    }

    /// Whether the skill has no message.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use pob_core::{Game, SkillState};

    use super::SkillMessages;
    use crate::{AllocationCounts, UnifiedCalcOutput, sidebar_view};

    fn skill(info: Option<&str>, info2: Option<&str>) -> SkillState {
        SkillState {
            info_message: info.map(str::to_owned),
            info_message2: info2.map(str::to_owned),
            ..SkillState::default()
        }
    }

    #[test]
    fn short_message_is_one_line_with_its_detail() {
        let messages = SkillMessages::of(&skill(
            Some("No Cast On Crit Triggering Skill Found"),
            Some("DPS reported assuming Self-Cast"),
        ));
        assert_eq!(messages.lines, ["No Cast On Crit Triggering Skill Found"]);
        assert_eq!(
            messages.detail.as_deref(),
            Some("DPS reported assuming Self-Cast")
        );
    }

    #[test]
    fn long_message_breaks_at_each_colon() {
        let message = "Cast when Damage Taken's Trigger: Molten Shell:2 attached Brands";
        let messages = SkillMessages::of(&skill(Some(message), None));
        assert_eq!(
            messages.lines,
            [
                "Cast when Damage Taken's Trigger",
                "Molten Shell",
                "2 attached Brands"
            ]
        );
    }

    #[test]
    fn detail_needs_a_message() {
        let messages = SkillMessages::of(&skill(None, Some("No Mirage Archer active skill found")));
        assert!(messages.is_empty());
        assert_eq!(messages.detail, None);
    }

    #[test]
    fn sidebar_has_the_messages_of_each_actor_and_the_disable_reason()
    -> Result<(), serde_json::Error> {
        let data = pob_fixtures::display(Game::Poe1)?;
        let points = AllocationCounts::default();
        let mut output = UnifiedCalcOutput::poe1_stats([("Life", 100.0), ("Minion.Life", 50.0)]);
        output.skill.disable(Some("This skill requires a Shield"));
        output.skill.info_message = Some("2 Mirage Archers using Tornado Shot".to_owned());
        output.minion_skill.info_message = Some("Summon Holy Relic Trigger".to_owned());
        let view = sidebar_view(&data, &output, &points);
        assert_eq!(
            view.player_messages.lines,
            ["2 Mirage Archers using Tornado Shot"]
        );
        assert_eq!(view.minion_messages.lines, ["Summon Holy Relic Trigger"]);
        assert_eq!(
            view.disable_reason.as_deref(),
            Some("This skill requires a Shield")
        );

        // Upstream shows an empty reason when the engine gives none, and no minion messages
        // without a minion.
        let mut output = UnifiedCalcOutput::poe1_stats([("Life", 100.0)]);
        output.skill.disable(None);
        output.minion_skill.info_message = Some("Summon Holy Relic Trigger".to_owned());
        let view = sidebar_view(&data, &output, &points);
        assert_eq!(view.disable_reason.as_deref(), Some(""));
        assert!(view.minion_messages.is_empty());
        Ok(())
    }
}
