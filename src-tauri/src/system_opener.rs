//! Opens folders and web pages with the default app of the operating system.

/// The only web site that the app opens. The link holds only names that the user checked.
const POE_NINJA: &str = "https://poe.ninja/";

/// Opens `target`, a path or a URL, with the default app of the system.
pub(crate) fn open_with_system(target: &str) -> Result<(), String> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

/// An error when the app does not open `url`.
fn check_external_url(url: &str) -> Result<(), String> {
    if url.starts_with(POE_NINJA) {
        Ok(())
    } else {
        Err(format!("the app opens only {POE_NINJA} links, not {url}"))
    }
}

/// Opens a poe.ninja page in the browser of the system. Other URLs are an error.
#[tauri::command]
pub(crate) async fn open_external_url(url: String) -> Result<(), String> {
    check_external_url(&url)?;
    open_with_system(&url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_poe_ninja_pages_open() {
        assert_eq!(
            check_external_url("https://poe.ninja/builds/settlers?class=Juggernaut"),
            Ok(())
        );
        for url in [
            "http://poe.ninja/builds/settlers",
            "https://poe.ninja.example.com/builds",
            "https://example.com/?https://poe.ninja/",
            "file:///etc/passwd",
            "https://poe.ninja",
            "",
        ] {
            assert!(check_external_url(url).is_err(), "{url}");
        }
    }
}
