use std::process::Command;

use crate::NumberLocale;

pub(crate) fn number_locale() -> Option<NumberLocale> {
    let output = Command::new("locale")
        .args(["-k", "LC_NUMERIC"])
        .output()
        .ok()?;
    let text = std::str::from_utf8(&output.stdout).ok()?;
    parse_locale(text)
}

fn parse_locale(text: &str) -> Option<NumberLocale> {
    let setting = |key| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find_map(|(name, value)| (name == key).then(|| value.trim_matches('"')))
    };
    let mut groups = Vec::new();
    let mut repeat = true;
    for size in setting("grouping")?.split(';') {
        match size.parse::<usize>() {
            Ok(0) => break,
            Ok(size) => groups.push(size),
            Err(_) => {
                repeat = false;
                break;
            }
        }
    }
    Some(NumberLocale::new(
        setting("decimal_point")?.to_owned(),
        setting("thousands_sep")?.to_owned(),
        groups,
        repeat,
    ))
}

#[cfg(test)]
mod tests {
    use super::parse_locale;

    #[test]
    fn reads_posix_number_settings() -> Result<(), &'static str> {
        let text = "decimal_point=\",\"\nthousands_sep=\" \"\ngrouping=3;2";
        let locale = parse_locale(text).ok_or("missing locale")?;
        assert_eq!(locale.format("-1234567.890"), "-12 34 567,890");
        let locale = parse_locale("decimal_point=\".\"\nthousands_sep=\"\"\ngrouping=-1")
            .ok_or("missing locale")?;
        assert_eq!(locale.format("1234.5"), "1234.5");
        Ok(())
    }
}
