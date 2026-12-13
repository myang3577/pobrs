//! A typed value of an `<Input>` or a `<Placeholder>`.

use serde::{Deserialize, Serialize};

/// A typed config value from an `<Input>` or `<Placeholder>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ConfigInput {
    /// A `boolean` value.
    Bool {
        /// Option name.
        name: String,
        /// Option value.
        value: bool,
    },
    /// A `number` value.
    Number {
        /// Option name.
        name: String,
        /// Option value.
        value: f64,
    },
    /// A `string` value.
    Text {
        /// Option name.
        name: String,
        /// Option value.
        value: String,
    },
}

impl ConfigInput {
    /// Returns the option name.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Bool { name, .. } | Self::Number { name, .. } | Self::Text { name, .. } => name,
        }
    }

    /// Sets the option name.
    pub fn set_name(&mut self, new_name: String) {
        match self {
            Self::Bool { name, .. } | Self::Number { name, .. } | Self::Text { name, .. } => {
                *name = new_name;
            }
        }
    }

    /// Returns the value as text: `true` or `false`, the number, or the string.
    #[must_use]
    pub fn value_text(&self) -> String {
        match self {
            Self::Bool { value, .. } => value.to_string(),
            // IEEE 754 addition maps `-0.0` to `+0.0`, avoiding `"-0"`.
            Self::Number { value, .. } => (*value + 0.0).to_string(),
            Self::Text { value, .. } => value.clone(),
        }
    }
}
