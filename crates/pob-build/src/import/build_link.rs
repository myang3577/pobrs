//! Links to the build sites of upstream `BuildSiteTools.lua`.
//!
//! Upstream has one list of sites for each game. `pobrs` accepts the links of both lists, because
//! the build of a link tells its game. It also accepts the build pages of Mobalytics. Nothing here
//! uses the network.

use pob_core::Game;

use super::build_sites::{BUILD_SITES, BuildSite};
use super::mobalytics::{self, MobalyticsPage};
use super::protocol_link::find_protocol_link;
use crate::BuildError;

/// The text of a share link up to the host.
pub(super) const HTTPS: &str = "https://";

/// Where the build of a link is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildLinkSource {
    /// Address of a raw build code.
    Code(String),
    /// A build page of Mobalytics.
    Mobalytics(MobalyticsPage),
}

#[cfg(test)]
impl BuildLinkSource {
    /// The address of a raw build code, or empty.
    pub(super) fn code_url(self) -> String {
        match self {
            Self::Code(url) => url,
            Self::Mobalytics(_) => String::new(),
        }
    }
}

/// A link to a build on a build site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildLink {
    /// Name of the site.
    pub site: &'static str,
    /// Where the build is.
    pub source: BuildLinkSource,
    /// The link of the build page, which a save writes as `importLink`.
    pub link: String,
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

/// Returns `text` with each `%XX` replaced by its byte.
pub(super) fn decode_percent(text: &str) -> String {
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

/// The build of a link to a build site page. `game` selects the site list for a link that both
/// lists have.
fn site_link(url: &str, game: Game) -> Result<BuildLink, BuildError> {
    let (host, path) = split_https_url(url).ok_or_else(|| {
        BuildError::InvalidInput("build links must start with \"https://\"".to_owned())
    })?;
    let path = plain_path(path);
    if let Some(page) = MobalyticsPage::from_link(&host, path) {
        return Ok(BuildLink {
            site: mobalytics::LABEL,
            source: BuildLinkSource::Mobalytics(page),
            link: url.to_owned(),
        });
    }
    let is_other_game = |site: &&BuildSite| site.game.is_some_and(|other| other != game);
    let (other, own): (Vec<_>, Vec<_>) = BUILD_SITES.iter().partition(is_other_game);
    own.into_iter()
        .chain(other)
        .find_map(|site| {
            site.raw_url(&host, path).map(|raw| BuildLink {
                site: site.label,
                source: BuildLinkSource::Code(raw),
                link: url.to_owned(),
            })
        })
        .ok_or_else(|| {
            let mut labels: Vec<&str> = BUILD_SITES.iter().map(|site| site.label).collect();
            labels.dedup();
            labels.push(mobalytics::LABEL);
            BuildError::InvalidInput(format!(
                "not a build link from a supported site ({})",
                labels.join(", ")
            ))
        })
}

/// Returns the link in pasted text. `None` when the text is not a link, so it can be a share code
/// or XML. `active_game` selects the site list for a link that both lists have. A `pob:` or
/// `pob2:` link of the protocol handler selects the list of its game and keeps its path and query,
/// as upstream.
///
/// # Errors
///
/// Returns [`BuildError::InvalidInput`] if the text is a link other than a build site HTTPS link
/// or a protocol link of a known site.
pub fn find_build_link(text: &str, active_game: Game) -> Result<Option<BuildLink>, BuildError> {
    let trimmed = text.trim_matches(|c: char| c.is_whitespace() || c == '?');
    if let Some(found) = find_protocol_link(trimmed) {
        return found.map(Some);
    }
    let is_link = ["http://", "https://"].iter().any(|scheme| {
        trimmed
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    });
    if !is_link {
        return Ok(None);
    }
    let target = redirect_target(trimmed);
    site_link(target.as_deref().unwrap_or(trimmed), active_game).map(Some)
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

    #[test]
    fn a_mobalytics_link_tells_the_page_and_its_game() {
        let page = |link: &str| match find_build_link(link, Game::Poe1) {
            Ok(Some(BuildLink {
                site: "Mobalytics",
                source: BuildLinkSource::Mobalytics(page),
                ..
            })) => Some((page.game, page.slug)),
            _ => None,
        };
        let cases = [
            (
                "https://mobalytics.gg/poe-2/builds/ice-monk",
                Some((Game::Poe2, "ice-monk")),
            ),
            (
                "https://www.mobalytics.gg/poe/builds/a_1/?ref=x#top",
                Some((Game::Poe1, "a_1")),
            ),
            ("https://mobalytics.gg/poe-2/builds/", None),
            ("https://mobalytics.gg/poe-2/builds/a/b", None),
            ("https://mobalytics.gg/poe-2/builds/a%22b", None),
            ("https://mobalytics.gg/poe-2/profile/someone/builds/a", None),
            ("https://mobalytics.gg/lol/builds/a", None),
            ("https://mobalytics.gg.example.com/poe/builds/a", None),
            ("http://mobalytics.gg/poe/builds/a", None),
        ];
        for (link, expected) in cases {
            let expected = expected.map(|(game, slug)| (game, slug.to_owned()));
            assert_eq!(page(link), expected, "{link}");
        }
    }

    /// The raw address and the site of a link, or the error text.
    fn raw(link: &str, game: Game) -> Result<(String, &'static str), String> {
        match find_build_link(link, game) {
            Ok(Some(found)) => Ok((found.source.code_url(), found.site)),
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
    fn a_link_keeps_its_page_link_and_a_protocol_link_reads_the_site_of_upstream()
    -> Result<(), BuildError> {
        let page = |text: &str, game| {
            find_build_link(text, game)
                .map(|found| found.map(|link| (link.source.code_url(), link.link)))
        };
        assert_eq!(
            page(
                "https://www.youtube.com/redirect?q=https%3A%2F%2Fpobb.in%2Fabc ",
                Game::Poe1
            )?,
            Some((
                "https://pobb.in/pob/abc".to_owned(),
                "https://pobb.in/abc".to_owned()
            ))
        );
        assert_eq!(
            page("pob://pastebinproxy/Ab12", Game::Poe2)?,
            Some((
                "https://pastebinp.com/raw/Ab12".to_owned(),
                "https://pastebin.com/Ab12".to_owned()
            ))
        );
        assert_eq!(
            page("pob2://poeninja/x1", Game::Poe1)?,
            Some((
                "https://poe.ninja/poe2/pob/raw/x1".to_owned(),
                "https://poe.ninja/poe2/pob/x1".to_owned()
            ))
        );
        let ninja =
            "overview/code?account=heygyus-0416&name=RESURRECTTTTT&overview=covens&type=exp";
        assert_eq!(
            page(&format!("pob://poeninja/{ninja}"), Game::Poe2)?,
            Some((
                format!("https://poe.ninja/poe1/pob/raw/{ninja}"),
                format!("https://poe.ninja/poe1/pob/{ninja}")
            ))
        );
        for text in ["pob://example/abc", "pob://pobbin/../abc"] {
            assert!(find_build_link(text, Game::Poe1).is_err(), "{text}");
        }
        Ok(())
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
                    Err(BuildError::InvalidInput(_))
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
