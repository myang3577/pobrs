use objc2::rc::autoreleasepool;
use objc2_foundation::{NSLocale, NSNumberFormatter, NSNumberFormatterStyle};

use crate::NumberLocale;

pub(crate) fn number_locale() -> NumberLocale {
    autoreleasepool(|_| {
        let formatter = NSNumberFormatter::new();
        formatter.setLocale(Some(&NSLocale::currentLocale()));
        formatter.setNumberStyle(NSNumberFormatterStyle::DecimalStyle);
        let mut groups = Vec::new();
        if formatter.usesGroupingSeparator() {
            groups.push(formatter.groupingSize());
            let secondary = formatter.secondaryGroupingSize();
            if secondary != 0 {
                groups.push(secondary);
            }
        }
        NumberLocale::new(
            formatter.decimalSeparator().to_string(),
            formatter.groupingSeparator().to_string(),
            groups,
            true,
        )
    })
}
