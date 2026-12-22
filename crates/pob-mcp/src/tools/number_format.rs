//! The separators of the numbers in answer text, which follow the number format of the user.

use pob_format::NumberLocale;
use schemars::JsonSchema;
use serde::Serialize;

/// The separators of the numbers in the text of an answer, such as the sidebar values. JSON
/// numbers do not use them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct NumberFormat {
    /// Decimal separator, for example `.` in `5.4` or `,` in `5,4`.
    pub(crate) decimal: String,
    /// Grouping separator of thousands, for example `,` in `5,432` or `.` in `5.432`. Empty when
    /// numbers have no grouping.
    pub(crate) grouping: String,
}

impl From<&NumberLocale> for NumberFormat {
    fn from(locale: &NumberLocale) -> Self {
        Self {
            decimal: locale.decimal().to_owned(),
            grouping: locale.grouping_separator().to_owned(),
        }
    }
}

impl NumberFormat {
    /// What the agent learns about the number text at the start of a connection.
    pub(crate) fn instructions(&self) -> String {
        let grouping = if self.grouping.is_empty() {
            "no grouping separator".to_owned()
        } else {
            format!("`{}` as the grouping separator", self.grouping)
        };
        format!(
            "Formatted numbers in text fields (sidebar values, breakdowns, and stat diffs) use \
             the user's locale: `{}` for decimals and {grouping}. Responses from `get_summary`, \
             `get_breakdown`, `evaluate_edits`, `apply_edits`, and `compare` include these \
             separators in `number_format`. Raw JSON numbers are unaffected.",
            self.decimal
        )
    }
}
