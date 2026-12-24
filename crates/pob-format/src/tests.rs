use super::{NumberLocale, localize_number};

#[test]
fn keeps_the_sign_digits_and_exponent() {
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    assert_eq!(locale.format("+1234567.50"), "+1.234.567,50");
    assert_eq!(locale.format("-0.00"), "-0,00");
    assert_eq!(locale.format("-1.25e+08"), "-1,25e+08");
    assert_eq!(locale.format("inf"), "inf");
    assert_eq!(locale.format("NaN"), "NaN");
    assert_eq!(localize_number("1234.50"), "1,234.50");
}

#[test]
fn applies_the_group_sizes_in_order() {
    let locale = NumberLocale::new(".".into(), " ".into(), vec![3, 2], true);
    assert_eq!(locale.format("12345678"), "1 23 45 678");
    let locale = NumberLocale::new(".".into(), " ".into(), vec![3, 2], false);
    assert_eq!(locale.format("12345678"), "123 45 678");
}

#[test]
fn accepts_the_local_decimal_separator_in_number_fields() {
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    assert_eq!(locale.format_input("1234.5"), "1234,5");
    assert_eq!(locale.parse_input("-1,5e1"), Some(-15.0));
    assert_eq!(locale.parse_input("1,5"), Some(1.5));
    assert_eq!(locale.parse_input("1.234,5"), None);
    assert_eq!(locale.parse_input("1,2,3"), None);
    assert_eq!(locale.parse_input("inf"), None);
}

#[test]
fn rejects_the_grouping_separator_in_number_fields() {
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    assert_eq!(locale.parse_input("1.000"), None);
    assert_eq!(locale.parse_input("-1.5e1"), None);
    let locale = NumberLocale::new(",".into(), "\u{a0}".into(), vec![3], true);
    assert_eq!(locale.parse_input("1.5"), Some(1.5));
    assert_eq!(locale.parse_input("1\u{a0}000"), None);
    let locale = NumberLocale::default();
    assert_eq!(locale.parse_input("1.5"), Some(1.5));
    assert_eq!(locale.parse_input("1,000"), None);
}

#[test]
fn reports_the_separators_that_it_writes() {
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    assert_eq!((locale.decimal(), locale.grouping_separator()), (",", "."));
    let locale = NumberLocale::new(",".into(), ".".into(), Vec::new(), true);
    assert_eq!(locale.grouping_separator(), "");
    assert_eq!(locale.format("1234"), "1234");
}

#[test]
fn reads_the_numbers_that_it_formats() {
    let locale = NumberLocale::new(",".into(), ".".into(), vec![3], true);
    assert_eq!(locale.parse_formatted("1.234.567,5"), Some(1_234_567.5));
    let locale = NumberLocale::new(",".into(), ".".into(), Vec::new(), true);
    assert_eq!(locale.parse_formatted("1234,5"), Some(1234.5));
    assert_eq!(locale.parse_formatted("-"), None);
}
