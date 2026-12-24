//! The text formats of the UI: number separators for display and numeric input, and the
//! syntax of every search ([`search`]).

use std::borrow::Cow;
use std::sync::OnceLock;

pub mod search;
mod system;

static SYSTEM: OnceLock<NumberLocale> = OnceLock::new();
static DEFAULT: NumberLocale = NumberLocale {
    decimal: Cow::Borrowed("."),
    separator: Cow::Borrowed(","),
    groups: Cow::Borrowed(&[3]),
    repeat: true,
};

/// The decimal separator and digit grouping for a locale.
pub struct NumberLocale {
    decimal: Cow<'static, str>,
    separator: Cow<'static, str>,
    groups: Cow<'static, [usize]>,
    repeat: bool,
}

/// Read the system locale at application startup. Later calls use the same locale.
pub fn init_system_locale() {
    SYSTEM.get_or_init(system::number_locale);
}

/// The application locale, or the fixed default in tests and command-line tools.
#[must_use]
pub fn number_locale() -> &'static NumberLocale {
    SYSTEM.get().unwrap_or(&DEFAULT)
}

/// Localize an already rounded number in Rust's decimal notation.
#[must_use]
pub fn localize_number(number: &str) -> String {
    number_locale().format(number)
}

impl Default for NumberLocale {
    fn default() -> Self {
        Self {
            decimal: DEFAULT.decimal.clone(),
            separator: DEFAULT.separator.clone(),
            groups: DEFAULT.groups.clone(),
            repeat: DEFAULT.repeat,
        }
    }
}

impl NumberLocale {
    /// Use the given separators and group sizes, starting at the decimal point.
    ///
    /// With `repeat`, use the last size for all remaining groups. An empty list disables grouping.
    #[must_use]
    pub fn new(decimal: String, separator: String, groups: Vec<usize>, repeat: bool) -> Self {
        Self {
            decimal: decimal.into(),
            separator: separator.into(),
            groups: groups.into(),
            repeat,
        }
    }

    /// The decimal separator.
    #[must_use]
    pub fn decimal(&self) -> &str {
        &self.decimal
    }

    /// The grouping separator. Empty when the locale does not group digits.
    #[must_use]
    pub fn grouping_separator(&self) -> &str {
        if self.groups.first().is_some_and(|&size| size > 0) {
            &self.separator
        } else {
            ""
        }
    }

    /// Localize decimal and grouping separators. Keep the sign, digits and exponent as given.
    #[must_use]
    pub fn format(&self, number: &str) -> String {
        let (mantissa, exponent) = number.split_at(number.find(['e', 'E']).unwrap_or(number.len()));
        let (integer, fraction) = mantissa.split_at(mantissa.find('.').unwrap_or(mantissa.len()));
        let (sign, digits) = integer.split_at(usize::from(integer.starts_with(['-', '+'])));
        let mut out = String::with_capacity(number.len());
        out.push_str(sign);
        if !self.separator.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
            self.write_groups(digits, &mut out);
        } else {
            out.push_str(digits);
        }
        if let Some(fraction) = fraction.strip_prefix('.') {
            out.push_str(&self.decimal);
            out.push_str(fraction);
        }
        out.push_str(exponent);
        out
    }

    /// Localize an editable number without inserting grouping separators.
    #[must_use]
    pub fn format_input(&self, number: &str) -> String {
        number.replace('.', &self.decimal)
    }

    /// Parse a finite decimal number. Accept the locale decimal separator, or a period when the
    /// period is not the grouping separator.
    ///
    /// Reject text with a grouping separator: in a `1.000` locale, reading it as `1.0` would
    /// silently store a value 1,000 times too small.
    #[must_use]
    pub fn parse_input(&self, text: &str) -> Option<f64> {
        let grouping = self.grouping_separator();
        if !grouping.is_empty() && text.contains(grouping) {
            return None;
        }
        let normalized = if self.decimal == "." || !text.contains(self.decimal.as_ref()) {
            Cow::Borrowed(text)
        } else {
            Cow::Owned(text.replace(self.decimal.as_ref(), "."))
        };
        normalized
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
    }

    /// Parse a number that this locale formatted, with its grouping separators.
    #[must_use]
    pub fn parse_formatted(&self, text: &str) -> Option<f64> {
        let grouping = self.grouping_separator();
        if grouping.is_empty() {
            self.parse_input(text)
        } else {
            self.parse_input(&text.replace(grouping, ""))
        }
    }

    fn write_groups(&self, digits: &str, out: &mut String) {
        let mut end = digits.len();
        let mut boundaries = Vec::new();
        let mut sizes = self.groups.iter().copied();
        while let Some(size) = sizes
            .next()
            .or_else(|| self.repeat.then(|| self.groups.last().copied()).flatten())
        {
            if size == 0 || size >= end {
                break;
            }
            end -= size;
            boundaries.push(end);
        }
        let mut start = 0;
        for end in boundaries.into_iter().rev() {
            out.push_str(&digits[start..end]);
            out.push_str(&self.separator);
            start = end;
        }
        out.push_str(&digits[start..]);
    }
}

#[cfg(test)]
mod tests;
