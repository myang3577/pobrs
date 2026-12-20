//! The build number of the installed game client.

use std::path::Path;

use crate::error::Error;

/// The build number of the game client of an install: `CFBundleVersion` of the `Info.plist` of
/// the macOS app next to the `Content.ggpk` pack or in the install folder.
///
/// # Errors
///
/// Returns an error if the install folder has no client app or its `Info.plist` has no build
/// number.
pub fn client_build(install: &Path) -> Result<u32, Error> {
    let folder = if install.is_dir() {
        install
    } else {
        install.parent().unwrap_or(install)
    };
    let not_found = || {
        Error::NotFound(format!(
            "the client build: no {}/*.app/Contents/Info.plist with CFBundleVersion",
            folder.display()
        ))
    };
    let entries =
        std::fs::read_dir(folder).map_err(|err| Error::io(folder.display().to_string(), err))?;
    let mut apps: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "app"))
        .collect();
    apps.sort();
    let app = apps.first().ok_or_else(not_found)?;
    let plist_path = app.join("Contents/Info.plist");
    let plist = std::fs::read_to_string(&plist_path)
        .map_err(|err| Error::io(plist_path.display().to_string(), err))?;
    plist_string(&plist, "CFBundleVersion")
        .and_then(|value| value.parse().ok())
        .ok_or_else(not_found)
}

/// The `<string>` value of a key of an `XML` property list.
fn plist_string<'a>(plist: &'a str, key: &str) -> Option<&'a str> {
    let after_key = plist.split_once(&format!("<key>{key}</key>"))?.1;
    let value = after_key.trim_start().strip_prefix("<string>")?;
    Some(value.split_once("</string>")?.0.trim())
}

#[cfg(test)]
mod tests {
    use super::plist_string;

    #[test]
    fn reads_plist_strings() {
        let plist = "<dict>\n\t<key>CFBundleShortVersionString</key>\n\t<string>1.0</string>\n\t\
            <key>CFBundleVersion</key>\n\t<string>334416</string>\n</dict>";
        assert_eq!(plist_string(plist, "CFBundleVersion"), Some("334416"));
        assert_eq!(
            plist_string(plist, "CFBundleShortVersionString"),
            Some("1.0")
        );
        assert_eq!(plist_string(plist, "CFBundleName"), None);
    }
}
