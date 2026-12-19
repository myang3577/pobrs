use windows_registry::CURRENT_USER;

use crate::NumberLocale;

pub(crate) fn number_locale() -> Option<NumberLocale> {
    let key = CURRENT_USER.open("Control Panel\\International").ok()?;
    let decimal = key.get_string("sDecimal").ok()?;
    let separator = key.get_string("sThousand").ok()?;
    let grouping = key.get_string("sGrouping").ok()?;
    let groups = grouping
        .split(';')
        .map_while(|size| size.parse::<usize>().ok().filter(|&size| size != 0))
        .collect();
    Some(NumberLocale::new(
        decimal,
        separator,
        groups,
        grouping.ends_with(";0"),
    ))
}
