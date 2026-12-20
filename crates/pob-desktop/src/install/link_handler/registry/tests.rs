use std::path::Path;

use super::{RegistryValue, scheme_values};

#[test]
fn windows_registers_the_scheme_for_the_current_user() {
    let exe = Path::new(r"C:\Users\exile\AppData\Local\Path of Building\pobrs.exe");
    let value = |key: &str, name: &'static str, data: &str| RegistryValue {
        key: key.to_owned(),
        name,
        data: data.to_owned(),
    };
    assert_eq!(
        scheme_values(exe, "pob2"),
        [
            value(r"Software\Classes\pob2", "", "URL:pob2"),
            value(r"Software\Classes\pob2", "URL Protocol", ""),
            value(
                r"Software\Classes\pob2\DefaultIcon",
                "",
                r#""C:\Users\exile\AppData\Local\Path of Building\pobrs.exe",0"#
            ),
            value(
                r"Software\Classes\pob2\shell\open\command",
                "",
                r#""C:\Users\exile\AppData\Local\Path of Building\pobrs.exe" "%1""#
            ),
        ]
    );
}
