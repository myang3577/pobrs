//! Windows: the URL protocol keys of each scheme in `HKEY_CURRENT_USER\Software\Classes`, which
//! take precedence over the keys of an installer for all users. The values match the keys that the
//! `pobrs` installer writes.

use std::path::Path;

/// The protocol name that the `pobrs` installer writes.
const PROTOCOL_NAME: &str = "URL:com.myang3577.pobrs protocol";

/// One string value of the registry under `HKEY_CURRENT_USER`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct RegistryValue {
    /// The key path below `HKEY_CURRENT_USER`.
    pub key: String,
    /// The value name. Empty for the default value of the key.
    pub name: &'static str,
    /// The string data.
    pub data: String,
}

/// The values that make `exe` open the links of `scheme`.
pub(super) fn scheme_values(exe: &Path, scheme: &str) -> [RegistryValue; 4] {
    let exe = exe.display();
    let key = format!(r"Software\Classes\{scheme}");
    [
        RegistryValue {
            key: key.clone(),
            name: "",
            data: PROTOCOL_NAME.to_owned(),
        },
        RegistryValue {
            key: key.clone(),
            name: "URL Protocol",
            data: String::new(),
        },
        RegistryValue {
            key: format!(r"{key}\DefaultIcon"),
            name: "",
            data: format!("\"{exe}\",0"),
        },
        RegistryValue {
            key: format!(r"{key}\shell\open\command"),
            name: "",
            data: format!("\"{exe}\" \"%1\""),
        },
    ]
}

/// Writes the protocol keys of each scheme for the running `pobrs.exe`.
#[cfg(target_os = "windows")]
pub(super) struct UserClasses;

#[cfg(target_os = "windows")]
impl super::SchemeHandlers for UserClasses {
    fn claim(&self, schemes: &[&str]) -> Result<(), String> {
        use winreg::RegKey;
        use winreg::enums::HKEY_CURRENT_USER;

        let exe = std::env::current_exe()
            .map_err(|error| format!("pobrs cannot find its executable: {error}"))?;
        let user = RegKey::predef(HKEY_CURRENT_USER);
        for value in schemes
            .iter()
            .flat_map(|scheme| scheme_values(&exe, scheme))
        {
            let (key, _) = user
                .create_subkey(&value.key)
                .map_err(|error| format!("Windows cannot create {}: {error}", value.key))?;
            key.set_value(value.name, &value.data)
                .map_err(|error| format!("Windows cannot write {}: {error}", value.key))?;
        }
        Ok(())
    }
}
