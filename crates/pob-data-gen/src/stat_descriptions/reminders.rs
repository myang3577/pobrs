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
    /// The ID and the shown text of each reminder of `variant`, in order. An ID without a text
    /// gives nothing.
    pub fn reminders<'a>(
        &'a self,
        variant: &'a StatDescriptionVariant,
        ruthless: bool,
    ) -> impl Iterator<Item = (&'a str, &'a str)> {
        variant.reminder_ids.iter().filter_map(move |id| {
            let text = self.reminder_texts.get(id)?;
            Some((id.as_str(), text.shown(ruthless)))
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
        let variant = StatDescriptionVariant {
            limits: Vec::new(),
            text: "{0}".to_owned(),
            transforms: Vec::new(),
            gem_quality: false,
            reminder_ids: [
                "ReminderTextRage",
                "ReminderTextMissing",
                "ReminderTextOnslaught",
            ]
            .map(str::to_owned)
            .to_vec(),
        };
        let standard: Vec<_> = descriptions.reminders(&variant, false).collect();
        assert_eq!(
            standard,
            [
                ("ReminderTextRage", "(Rage)"),
                ("ReminderTextOnslaught", "(Onslaught: speed)")
            ]
        );
        let ruthless: Vec<_> = descriptions.reminders(&variant, true).collect();
        assert_eq!(
            ruthless,
            [
                ("ReminderTextRage", "(Rage)"),
                ("ReminderTextOnslaught", "(Onslaught: ruthless)")
            ]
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
