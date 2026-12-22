//! Reminder texts of the variants: the `reminderstring` IDs of a variant and their texts from
//! `Data/ReminderText`.

use serde::{Deserialize, Serialize};

use super::{StatDescriptionVariant, StatDescriptions};

/// The texts of a `ReminderText` row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderText {
    /// The text (`Text`), with its parentheses.
    pub text: String,
    /// The Ruthless text (`Text2`). `None` when Ruthless shows [`Self::text`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruthless_text: Option<String>,
}

/// A resolved reminder of a stat description line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatReminder {
    /// `ReminderText` ID, used to show each reminder once per tooltip.
    pub id: String,
    /// Resolved reminder text for the build's ruleset.
    pub text: String,
}

impl ReminderText {
    /// The text that a build shows: the Ruthless text when `ruthless` and the row has one.
    #[must_use]
    pub fn shown(&self, ruthless: bool) -> &str {
        match &self.ruthless_text {
            Some(text) if ruthless => text,
            _ => &self.text,
        }
    }
}

impl StatDescriptions {
    /// The ID and the shown text of each reminder of `variant`, in order. An ID without a text or
    /// whose text starts with `[DNT]` gives nothing.
    pub fn reminders<'a>(
        &'a self,
        variant: &'a StatDescriptionVariant,
        ruthless: bool,
    ) -> impl Iterator<Item = (&'a str, &'a str)> {
        variant.reminder_ids.iter().filter_map(move |id| {
            let text = self.reminder_texts.get(id)?.shown(ruthless);
            (!text.starts_with("[DNT]")).then_some((id.as_str(), text))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn reminder(text: &str, ruthless_text: Option<&str>) -> ReminderText {
        ReminderText {
            text: text.to_owned(),
            ruthless_text: ruthless_text.map(str::to_owned),
        }
    }

    fn variant(ids: &[&str]) -> StatDescriptionVariant {
        StatDescriptionVariant {
            limits: Vec::new(),
            text: "{0}".to_owned(),
            transforms: Vec::new(),
            gem_quality: false,
            reminder_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    fn resolved<'a>(
        descriptions: &'a StatDescriptions,
        ids: &'a [&'a str],
        ruthless: bool,
    ) -> Vec<(String, String)> {
        let var = variant(ids);
        descriptions
            .reminders(&var, ruthless)
            .map(|(id, text)| (id.to_owned(), text.to_owned()))
            .collect()
    }

    #[test]
    fn resolves_the_reminders_of_a_variant_in_order() {
        let descriptions = StatDescriptions {
            reminder_texts: BTreeMap::from([
                (
                    "ReminderTextOnslaught".to_owned(),
                    reminder("(Onslaught: speed)", Some("(Onslaught: ruthless)")),
                ),
                ("ReminderTextRage".to_owned(), reminder("(Rage)", None)),
            ]),
            ..StatDescriptions::default()
        };
        let ids = [
            "ReminderTextRage",
            "ReminderTextMissing",
            "ReminderTextOnslaught",
        ];
        assert_eq!(
            resolved(&descriptions, &ids, false),
            [
                ("ReminderTextRage".to_owned(), "(Rage)".to_owned()),
                (
                    "ReminderTextOnslaught".to_owned(),
                    "(Onslaught: speed)".to_owned()
                ),
            ]
        );
        assert_eq!(
            resolved(&descriptions, &ids, true),
            [
                ("ReminderTextRage".to_owned(), "(Rage)".to_owned()),
                (
                    "ReminderTextOnslaught".to_owned(),
                    "(Onslaught: ruthless)".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn hides_dnt_reminder_texts() {
        let descriptions = StatDescriptions {
            reminder_texts: BTreeMap::from([
                (
                    "ReminderTextGhostLanternBuff".to_owned(),
                    reminder("[DNT] (Internal note)", None),
                ),
                ("ReminderTextRage".to_owned(), reminder("(Rage)", None)),
                (
                    "ReminderTextRuthlessDnt".to_owned(),
                    reminder("(Standard)", Some("[DNT] (Hidden in ruthless)")),
                ),
            ]),
            ..StatDescriptions::default()
        };
        let ids = [
            "ReminderTextGhostLanternBuff",
            "ReminderTextRage",
            "ReminderTextRuthlessDnt",
        ];
        assert_eq!(
            resolved(&descriptions, &ids, false),
            [
                ("ReminderTextRage".to_owned(), "(Rage)".to_owned()),
                (
                    "ReminderTextRuthlessDnt".to_owned(),
                    "(Standard)".to_owned()
                ),
            ]
        );
        assert_eq!(
            resolved(&descriptions, &ids, true),
            [("ReminderTextRage".to_owned(), "(Rage)".to_owned())]
        );
    }

    #[test]
    fn skips_empty_reminder_fields_in_json() -> Result<(), serde_json::Error> {
        let variant: StatDescriptionVariant = serde_json::from_str(
            r#"{"limits":[[1,null]],"text":"{0}","transforms":[],"gem_quality":false}"#,
        )?;
        assert_eq!(variant.reminder_ids, [] as [String; 0]);
        assert!(!serde_json::to_string(&variant)?.contains("reminder_ids"));
        let descriptions: StatDescriptions =
            serde_json::from_str(r#"{"scopes":{},"value_names":{}}"#)?;
        assert_eq!(descriptions.reminder_texts, BTreeMap::new());
        assert_eq!(
            serde_json::to_string(&reminder("(Rage)", None))?,
            r#"{"text":"(Rage)"}"#
        );
        Ok(())
    }
}
