//! Links to the build sites of upstream `BuildSiteTools.lua`.
//!
//! Upstream has one list of sites for each game. `pobrs` accepts the links of both lists, because
//! the build of a link tells its game. Nothing here uses the network.

use pob_core::Game;

use crate::AppError;

/// The text of a share link up to the host.
const HTTPS: &str = "https://";

/// Characters that a part of a build link can have. The rest can change the meaning of a URL.
const PART_PUNCTUATION: [char; 4] = ['-', '_', '.', '~'];

/// A build site and the address of its raw build codes.
struct BuildSite {
    /// Name that the user sees.
    label: &'static str,
    /// Game of the site list that has this link. `None` when both lists have it.
    game: Option<Game>,
    /// Hosts of the links.
    hosts: &'static [&'static str],
    /// Paths of the links, up to the build ID.
    paths: &'static [&'static str],
    /// Address of the raw code, up to the build ID.
    raw_prefix: &'static str,
    /// Address of the raw code, after the build ID.
    raw_suffix: &'static str,
    /// A link that does not have one word as its ID is itself the address of a raw code.
    raw_links: bool,
}

const fn site(
    label: &'static str,
    game: Option<Game>,
    hosts: &'static [&'static str],
    paths: &'static [&'static str],
    raw: (&'static str, &'static str),
) -> BuildSite {
    BuildSite {
        label,
        game,
        hosts,
        paths,
        raw_prefix: raw.0,
        raw_suffix: raw.1,
        raw_links: false,
    }
}

const fn paste_site(
    label: &'static str,
    hosts: &'static [&'static str],
    raw: (&'static str, &'static str),
) -> BuildSite {
    BuildSite {
        raw_links: true,
        ..site(label, None, hosts, &[""], raw)
    }
}

/// `buildSites.websiteList` of both games.
const BUILD_SITES: [BuildSite; 11] = [
    site(
        "Maxroll",
        Some(Game::Poe1),
        &["maxroll.gg"],
        &["poe/pob/"],
        ("https://maxroll.gg/poe/api/pob/", ""),
    ),
    site(
        "Maxroll",
        Some(Game::Poe2),
        &["maxroll.gg"],
        &["poe2/pob/"],
        ("https://maxroll.gg/poe2/api/pob/", ""),
    ),
    site(
        "pob.codes",
        None,
        &["pob.codes"],
        &["b/"],
        ("https://api.pob.codes/", "/raw"),
    ),
    site(
        "pobb.in",
        None,
        &["pobb.in"],
        &[""],
        ("https://pobb.in/pob/", ""),
    ),
    site(
        "poe.ninja",
        Some(Game::Poe1),
        &["poe.ninja"],
        &["poe1/pob/", "poe/pob/", "pob/"],
        ("https://poe.ninja/poe1/pob/raw/", ""),
    ),
    site(
        "poe.ninja",
        Some(Game::Poe2),
        &["poe.ninja", "poe2.ninja"],
        &["poe2/pob/", "poe/pob/", "pob/"],
        ("https://poe.ninja/poe2/pob/raw/", ""),
    ),
    paste_site(
        "Pastebin.com",
        &["pastebin.com"],
        ("https://pastebin.com/raw/", ""),
    ),
    paste_site(
        "PastebinP.com",
        &["pastebinp.com"],
        ("https://pastebinp.com/raw/", ""),
    ),
    paste_site(
        "Rentry.co",
        &["rentry.co"],
        ("https://rentry.co/paste/", "/raw"),
    ),
    site(
        "poedb.tw",
        Some(Game::Poe1),
        &["poedb.tw"],
        &["pob/"],
        ("https://poedb.tw/pob/", "/raw"),
    ),
    site(
        "poe2db.tw",
        Some(Game::Poe2),
        &["poe2db.tw"],
        &["pob/"],
        ("https://poe2db.tw/pob/", "/raw"),
    ),
];

/// A link to a build on a build site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildLink {
    /// Name of the site.
    pub site: &'static str,
    /// Address of the raw build code.
    pub url: String,
}

/// Splits `https://host/path` into the lower-case host and the path without its first slash.
fn split_https_url(url: &str) -> Option<(String, &str)> {
    let scheme = url.get(..HTTPS.len())?;
    if !scheme.eq_ignore_ascii_case(HTTPS) {
        return None;
    }
    let rest = &url[HTTPS.len()..];
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    Some((host.to_ascii_lowercase(), path))
}

/// Returns the path without its query, fragment, and last slash.
fn plain_path(path: &str) -> &str {
    let end = path.find(['?', '#']).unwrap_or(path.len());
    path[..end].trim_end_matches('/')
}

/// Returns true if each part of `path` is a plain name, so the path cannot leave its place.
fn is_plain_path(path: &str) -> bool {
    path.split('/').all(|part| {
        !matches!(part, "" | "." | "..")
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || PART_PUNCTUATION.contains(&c))
    })
}

impl BuildSite {
    /// Returns the address of the raw build code of a link. `None` when the link is not of this
    /// site.
    fn raw_url(&self, host: &str, path: &str) -> Option<String> {
        if !self.hosts.contains(&host) {
            return None;
        }
        let id = self
            .paths
            .iter()
            .find_map(|prefix| path.strip_prefix(prefix))
            .filter(|id| is_plain_path(id))?;
        if self.raw_links && !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(format!("{HTTPS}{host}/{path}"));
        }
        Some(format!("{}{id}{}", self.raw_prefix, self.raw_suffix))
    }
}

/// Returns `text` with each `%XX` replaced by its byte.
fn decode_percent(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let decoded = (first == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        bytes.push(decoded.unwrap_or(first));
        rest = if decoded.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Returns the link inside a `YouTube` or Google redirect link.
fn redirect_target(url: &str) -> Option<String> {
    let (host, path) = split_https_url(url)?;
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let query = match host {
        "youtube.com" => path.strip_prefix("redirect?"),
        "google.com" => path.strip_prefix("url?"),
        _ => None,
    }?;
    query
        .split('&')
        .rev()
        .find_map(|pair| pair.strip_prefix("q="))
        .map(decode_percent)
}

/// Returns the link in pasted text. `None` when the text is not a link, so it can be a share code
/// or XML. `active_game` selects the site list for a link that both lists have.
///
/// # Errors
///
/// Returns [`AppError::InvalidInput`] if the text is a link, but not an HTTPS link of a build site.
pub fn find_build_link(text: &str, active_game: Game) -> Result<Option<BuildLink>, AppError> {
    let trimmed = text.trim_matches(|c: char| c.is_whitespace() || c == '?');
    let is_link = ["http://", "https://"].iter().any(|scheme| {
        trimmed
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    });
    if !is_link {
        return Ok(None);
    }
    let target = redirect_target(trimmed);
    let url = target.as_deref().unwrap_or(trimmed);
    let (host, path) = split_https_url(url).ok_or_else(|| {
        AppError::InvalidInput("a build link must start with \"https://\"".to_owned())
    })?;
    let path = plain_path(path);
    let is_other_game = |site: &&BuildSite| site.game.is_some_and(|game| game != active_game);
    let (other, own): (Vec<_>, Vec<_>) = BUILD_SITES.iter().partition(is_other_game);
    own.into_iter()
        .chain(other)
        .find_map(|site| {
            site.raw_url(&host, path).map(|url| BuildLink {
                site: site.label,
                url,
            })
        })
        .map(Some)
        .ok_or_else(|| {
            let mut labels: Vec<&str> = BUILD_SITES.iter().map(|site| site.label).collect();
            labels.dedup();
            AppError::InvalidInput(format!(
                "this is not a link to a build on a supported site ({})",
                labels.join(", ")
            ))
        })
}

/// Returns true if `url` is an HTTPS address on a host that a build site uses.
#[must_use]
pub fn is_build_site_url(url: &str) -> bool {
    split_https_url(url).is_some_and(|(host, _)| {
        BUILD_SITES.iter().any(|site| {
            site.hosts.contains(&host.as_str())
                || split_https_url(site.raw_prefix).is_some_and(|(raw_host, _)| raw_host == host)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The raw address and the site of a link, or the error text.
    fn raw(link: &str, game: Game) -> Result<(String, &'static str), String> {
        match find_build_link(link, game) {
            Ok(Some(found)) => Ok((found.url, found.site)),
            Ok(None) => Err("not a link".to_owned()),
            Err(err) => Err(err.to_string()),
        }
    }

    /// The expected addresses are the `downloadURL` results of upstream `BuildSiteTools.lua`.
    #[test]
    fn build_site_links_give_the_raw_addresses_of_upstream() {
        let cases = [
            (
                "https://maxroll.gg/poe/pob/abc123",
                "https://maxroll.gg/poe/api/pob/abc123",
            ),
            (
                "https://maxroll.gg/poe2/pob/abc123",
                "https://maxroll.gg/poe2/api/pob/abc123",
            ),
            (
                "https://pob.codes/b/a_b-1?ref=x",
                "https://api.pob.codes/a_b-1/raw",
            ),
            (
                "https://pobb.in/xz9HuGz0QQKc",
                "https://pobb.in/pob/xz9HuGz0QQKc",
            ),
            (
                "https://pobb.in/u/someone/guide",
                "https://pobb.in/pob/u/someone/guide",
            ),
            (
                "https://poe.ninja/poe1/pob/1a2b",
                "https://poe.ninja/poe1/pob/raw/1a2b",
            ),
            (
                "https://poe.ninja/poe2/pob/1a2b",
                "https://poe.ninja/poe2/pob/raw/1a2b",
            ),
            ("https://pastebin.com/Ab12", "https://pastebin.com/raw/Ab12"),
            (
                "https://pastebin.com/raw/Ab12",
                "https://pastebin.com/raw/Ab12",
            ),
            (
                "https://pastebinp.com/Ab12",
                "https://pastebinp.com/raw/Ab12",
            ),
            ("https://rentry.co/abc", "https://rentry.co/paste/abc/raw"),
            ("https://rentry.co/abc/raw", "https://rentry.co/abc/raw"),
            ("https://poedb.tw/pob/x1", "https://poedb.tw/pob/x1/raw"),
            ("https://poe2db.tw/pob/x1", "https://poe2db.tw/pob/x1/raw"),
        ];
        for game in [Game::Poe1, Game::Poe2] {
            for (link, expected) in cases {
                let found = raw(link, game).map(|(url, _)| url);
                assert_eq!(found.as_deref(), Ok(expected), "{link}");
            }
        }
    }

    #[test]
    fn the_active_game_decides_a_link_of_both_games() {
        let link = "https://poe.ninja/pob/1a2b";
        let expected = |game: &str| {
            Ok((
                format!("https://poe.ninja/{game}/pob/raw/1a2b"),
                "poe.ninja",
            ))
        };
        assert_eq!(raw(link, Game::Poe1), expected("poe1"));
        assert_eq!(raw(link, Game::Poe2), expected("poe2"));
    }

    #[test]
    fn pasted_links_are_trimmed_and_unwrapped() {
        let expected = Ok(("https://pobb.in/pob/abc".to_owned(), "pobb.in"));
        for link in [
            "  https://pobb.in/abc\n",
            "https://pobb.in/abc?",
            "HTTPS://POBB.IN/abc/",
            "https://pobb.in/abc#top",
            "https://www.youtube.com/redirect?event=x&q=https%3A%2F%2Fpobb.in%2Fabc&v=y",
            "https://www.google.com/url?sa=t&q=https://pobb.in/abc&usg=z",
        ] {
            assert_eq!(raw(link, Game::Poe1), expected, "{link}");
        }
    }

    #[test]
    fn codes_and_xml_are_not_links() {
        for text in ["", "eNrtVdtu", "<PathOfBuilding/>", "pobb.in/abc"] {
            assert!(
                matches!(find_build_link(text, Game::Poe1), Ok(None)),
                "{text}"
            );
        }
    }

    #[test]
    fn other_links_are_errors() {
        for link in [
            "http://pobb.in/abc",
            "https://example.com/abc",
            "https://pobb.in",
            "https://pobb.in.example.com/abc",
            "https://user@pobb.in/abc",
            "https://pobb.in:8443/abc",
            "https://pobb.in/../abc",
            "https://pobb.in/a b",
            "https://pobb.in/%2e%2e/abc",
            "https://poedb.tw/us/Fireball",
            "https://www.youtube.com/redirect?q=http%3A%2F%2Fpobb.in%2Fabc",
            "https://www.youtube.com/redirect?q=https%3A%2F%2Fexample.com%2Fabc",
        ] {
            assert!(
                matches!(
                    find_build_link(link, Game::Poe1),
                    Err(AppError::InvalidInput(_))
                ),
                "{link}"
            );
        }
    }

    #[test]
    fn only_https_addresses_of_the_sites_are_build_site_urls() {
        for url in [
            "https://pobb.in/pob/abc",
            "https://api.pob.codes/abc/raw",
            "https://poe.ninja/",
        ] {
            assert!(is_build_site_url(url), "{url}");
        }
        for url in [
            "http://pobb.in/pob/abc",
            "https://evil.pobb.in/abc",
            "https://pobb.in@example.com/",
            "https://example.com/pobb.in",
            "ftp://pobb.in/abc",
            "/pob/abc",
        ] {
            assert!(!is_build_site_url(url), "{url}");
        }
    }
}
