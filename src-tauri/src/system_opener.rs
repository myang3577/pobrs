//! Opens poe.ninja pages in the browser of the system.

use url::Url;

/// The only web site that the app opens. The link holds only names that the user checked.
const POE_NINJA_HOST: &str = "poe.ninja";

/// The paths of the poe.ninja builds pages of the two games.
const BUILDS_PATHS: [&str; 2] = ["/builds/", "/poe2/builds/"];

/// The URL of a poe.ninja builds page, or an error when the app does not open `url`.
fn poe_ninja_builds_url(url: &str) -> Result<Url, String> {
    let rejected = || format!("the app opens only poe.ninja builds pages, not {url}");
    let parsed = Url::parse(url).map_err(|_| rejected())?;
    let builds_page = parsed.scheme() == "https"
        && parsed.host_str() == Some(POE_NINJA_HOST)
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.port().is_none()
        && BUILDS_PATHS
            .iter()
            .any(|path| parsed.path().starts_with(path));
    if builds_page {
        Ok(parsed)
    } else {
        Err(rejected())
    }
}

/// Opens a poe.ninja builds page in the browser of the system. Other URLs are an error.
#[tauri::command]
pub(crate) async fn open_external_url(url: String) -> Result<(), String> {
    let url = poe_ninja_builds_url(&url)?;
    open::that_detached(url.as_str()).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poe_ninja_builds_pages_open() {
        for (url, opened) in [
            (
                "https://poe.ninja/builds/settlers?class=Juggernaut",
                "https://poe.ninja/builds/settlers?class=Juggernaut",
            ),
            (
                "https://poe.ninja/poe2/builds/dawn?class=Warbringer&skills=Boneshatter,Herald%20of%20Ash",
                "https://poe.ninja/poe2/builds/dawn?class=Warbringer&skills=Boneshatter,Herald%20of%20Ash",
            ),
            (
                "HTTPS://POE.NINJA/builds/settlers",
                "https://poe.ninja/builds/settlers",
            ),
        ] {
            assert_eq!(
                poe_ninja_builds_url(url).map(String::from),
                Ok(opened.to_owned()),
                "{url}"
            );
        }
    }

    #[test]
    fn other_urls_do_not_open() {
        for url in [
            "http://poe.ninja/builds/settlers",
            "https://poe.ninja.example.com/builds/settlers",
            "https://example.com/?https://poe.ninja/builds/",
            "https://poe.ninja@evil.com/builds/settlers",
            "https://user:pass@poe.ninja/builds/settlers",
            "https://poe.ninja:8443/builds/settlers",
            "https://poe.ninja/,C:\\Windows\\System32\\calc.exe",
            "https://poe.ninja/",
            "https://poe.ninja/economy/settlers/currency",
            "https://poe.ninja/poe2/economy/dawn",
            "https://poe.ninja/buildsx/settlers",
            "https://poe.ninja",
            "file:///etc/passwd",
            "",
        ] {
            assert!(poe_ninja_builds_url(url).is_err(), "{url}");
        }
    }
}
