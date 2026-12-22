//! Links of the `pob:` and `pob2:` protocol handler of upstream `BuildSiteTools.lua`, such as
//! `pob://pobbin/<id>`. A build site page opens them to send a build to the app.
//!
//! As upstream `DownloadBuild`, the text after the site ID goes into the `downloadURL` of the site
//! with its path and query. poe.ninja sends the character of a build as a query:
//! `pob://poeninja/overview/code?account=<account>&name=<name>&overview=<league>&type=exp`.

use pob_core::Game;

use super::build_link::{BuildLink, BuildLinkSource, decode_percent};
use crate::BuildError;

/// Characters of a path part or a query other than letters and digits (RFC 3986 `unreserved`).
const UNRESERVED: [char; 4] = ['-', '_', '.', '~'];
/// Characters that a query can have other than unreserved characters and `%XX` escapes (RFC 3986
/// `sub-delims`, `:`, `@`, `/`, and `?`).
const QUERY_PUNCTUATION: [char; 15] = [
    '!', '$', '&', '\'', '(', ')', '*', '+', ',', ';', '=', ':', '@', '/', '?',
];

/// A site of the protocol handler: an entry of upstream `buildSites.websiteList`.
struct ProtocolSite {
    game: Game,
    /// Upstream `id`, in lower case as upstream matches it.
    id: &'static str,
    /// Upstream `label`, as [`super::build_sites::BuildSite`] has it.
    label: &'static str,
    /// Upstream `linkURL` up to the build ID: the link that a save writes as `importLink`.
    link: &'static str,
    /// Upstream `downloadURL`, before and after the build ID.
    raw: (&'static str, &'static str),
}

const fn site(
    game: Game,
    id: &'static str,
    label: &'static str,
    link: &'static str,
    raw: (&'static str, &'static str),
) -> ProtocolSite {
    ProtocolSite {
        game,
        id,
        label,
        link,
        raw,
    }
}

/// `buildSites.websiteList` of both games.
const PROTOCOL_SITES: [ProtocolSite; 16] = [
    site(
        Game::Poe1,
        "maxroll",
        "Maxroll",
        "https://maxroll.gg/poe/pob/",
        ("https://maxroll.gg/poe/api/pob/", ""),
    ),
    site(
        Game::Poe1,
        "pobcodes",
        "pob.codes",
        "https://pob.codes/b/",
        ("https://api.pob.codes/", "/raw"),
    ),
    site(
        Game::Poe1,
        "pobbin",
        "pobb.in",
        "https://pobb.in/",
        ("https://pobb.in/pob/", ""),
    ),
    site(
        Game::Poe1,
        "poeninja",
        "poe.ninja",
        "https://poe.ninja/poe1/pob/",
        ("https://poe.ninja/poe1/pob/raw/", ""),
    ),
    site(
        Game::Poe1,
        "pastebin",
        "Pastebin.com",
        "https://pastebin.com/",
        ("https://pastebin.com/raw/", ""),
    ),
    site(
        Game::Poe1,
        "pastebinproxy",
        "PastebinP.com",
        "https://pastebin.com/",
        ("https://pastebinp.com/raw/", ""),
    ),
    site(
        Game::Poe1,
        "rentry",
        "Rentry.co",
        "https://rentry.co/",
        ("https://rentry.co/paste/", "/raw"),
    ),
    site(
        Game::Poe1,
        "poedb",
        "poedb.tw",
        "https://poedb.tw/pob/",
        ("https://poedb.tw/pob/", "/raw"),
    ),
    site(
        Game::Poe2,
        "maxroll",
        "Maxroll",
        "https://maxroll.gg/poe2/pob/",
        ("https://maxroll.gg/poe2/api/pob/", ""),
    ),
    site(
        Game::Poe2,
        "pobcodes",
        "pob.codes",
        "https://pob.codes/b/",
        ("https://api.pob.codes/", "/raw"),
    ),
    site(
        Game::Poe2,
        "pobbin",
        "pobb.in",
        "https://pobb.in/",
        ("https://pobb.in/pob/", ""),
    ),
    site(
        Game::Poe2,
        "poeninja",
        "poe.ninja",
        "https://poe.ninja/poe2/pob/",
        ("https://poe.ninja/poe2/pob/raw/", ""),
    ),
    site(
        Game::Poe2,
        "poe2db",
        "poe2db.tw",
        "https://poe2db.tw/pob/",
        ("https://poe2db.tw/pob/", "/raw"),
    ),
    site(
        Game::Poe2,
        "pastebin",
        "Pastebin.com",
        "https://pastebin.com/",
        ("https://pastebin.com/raw/", ""),
    ),
    site(
        Game::Poe2,
        "pastebinproxy",
        "PastebinP.com",
        "https://pastebin.com/",
        ("https://pastebinp.com/raw/", ""),
    ),
    site(
        Game::Poe2,
        "rentry",
        "Rentry.co",
        "https://rentry.co/",
        ("https://rentry.co/paste/", "/raw"),
    ),
];

/// The game of a protocol scheme and the rest of the link after it.
fn split_scheme(uri: &str) -> Option<(Game, &str)> {
    if let Some(rest) = uri.strip_prefix("pob2:") {
        return Some((Game::Poe2, rest));
    }
    uri.strip_prefix("pob:").map(|rest| (Game::Poe1, rest))
}

fn is_separator(c: char) -> bool {
    matches!(c, '/' | '\\')
}

/// Returns true if each `%` of `text` starts a `%XX` escape and the other characters are letters,
/// digits, unreserved characters, or `extra`.
fn is_escaped(text: &str, extra: &[char]) -> bool {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let is_valid = if c == '%' {
            chars.next().is_some_and(|c| c.is_ascii_hexdigit())
                && chars.next().is_some_and(|c| c.is_ascii_hexdigit())
        } else {
            c.is_ascii_alphanumeric() || UNRESERVED.contains(&c) || extra.contains(&c)
        };
        if !is_valid {
            return false;
        }
    }
    true
}

/// Returns true if `path` has only names as parts, also after their `%XX` escapes are decoded, so
/// that the path cannot leave the place of the site.
fn is_plain_path(path: &str) -> bool {
    path.split('/').all(|part| {
        let decoded = decode_percent(part);
        is_escaped(part, &[])
            && !matches!(decoded.as_str(), "" | "." | "..")
            && !decoded.contains(is_separator)
    })
}

/// Returns the build link of `site` for the text after its ID: the path with its query, and
/// without its fragment, which a request does not send.
fn site_link(site: &ProtocolSite, rest: &str) -> Option<BuildLink> {
    let rest = rest.split_once('#').map_or(rest, |(before, _)| before);
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let path = path.trim_end_matches('/');
    if !is_plain_path(path) || !is_escaped(query, &QUERY_PUNCTUATION) {
        return None;
    }
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{query}")
    };
    let (raw_prefix, raw_suffix) = site.raw;
    Some(BuildLink {
        site: site.label,
        source: BuildLinkSource::Code(format!("{raw_prefix}{path}{raw_suffix}{query}")),
        link: format!("{}{path}{query}", site.link),
    })
}

/// Returns the build link of a protocol link, as upstream `DownloadBuild` and
/// `ParseImportLinkFromURI` read `^pob:[/\\]*<id>[/\\]+(.+)`. `None` when the text is not a
/// protocol link. An error when its site is not known or the rest is not a path and a query.
///
/// Upstream puts the whole rest where the `downloadURL` has the build ID. For a site whose raw
/// address has a part after the ID, such as `/raw`, the query goes after that part, so that the
/// address stays valid.
pub(super) fn find_protocol_link(uri: &str) -> Option<Result<BuildLink, BuildError>> {
    let (game, rest) = split_scheme(uri)?;
    let rest = rest.trim_start_matches(is_separator);
    let Some((site, rest)) = PROTOCOL_SITES
        .iter()
        .filter(|site| site.game == game)
        .find_map(|site| {
            let rest = rest.strip_prefix(site.id)?.strip_prefix(is_separator)?;
            Some((site, rest.trim_start_matches(is_separator)))
        })
        .filter(|(_, rest)| !rest.is_empty())
    else {
        return Some(Err(BuildError::InvalidInput(
            "unrecognized build site in protocol link".to_owned(),
        )));
    };
    Some(site_link(site, rest).ok_or_else(|| {
        BuildError::InvalidInput(format!(
            "this {} protocol link doesn't point to a build",
            site.label
        ))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(uri: &str) -> Option<(Game, String, String)> {
        let game = split_scheme(uri)?.0;
        find_protocol_link(uri)
            .and_then(Result::ok)
            .map(|link| (game, link.source.code_url(), link.link))
    }

    /// The expected addresses are the `downloadURL` and `linkURL` results of upstream
    /// `DownloadBuild` and `ParseImportLinkFromURI`.
    #[test]
    fn protocol_links_give_the_addresses_of_upstream() {
        let pobb = |game| {
            Some((
                game,
                "https://pobb.in/pob/abc".to_owned(),
                "https://pobb.in/abc".to_owned(),
            ))
        };
        assert_eq!(found("pob://pobbin/abc"), pobb(Game::Poe1));
        assert_eq!(found("pob:pobbin\\abc"), pobb(Game::Poe1));
        assert_eq!(found("pob://pobbin/abc/"), pobb(Game::Poe1));
        assert_eq!(found("pob2://pobbin/abc"), pobb(Game::Poe2));
        assert_eq!(
            found("pob2://poeninja/x1"),
            Some((
                Game::Poe2,
                "https://poe.ninja/poe2/pob/raw/x1".to_owned(),
                "https://poe.ninja/poe2/pob/x1".to_owned(),
            ))
        );
        assert_eq!(
            found("pob://pastebinproxy/Ab12"),
            Some((
                Game::Poe1,
                "https://pastebinp.com/raw/Ab12".to_owned(),
                "https://pastebin.com/Ab12".to_owned(),
            ))
        );
        assert_eq!(
            found("pob://rentry/abc").map(|(_, url, _)| url),
            Some("https://rentry.co/paste/abc/raw".to_owned())
        );
    }

    /// The link of the "Open in Path of Building" button of a poe.ninja character page. The name
    /// stays escaped twice, as the page sends it.
    #[test]
    fn a_poe_ninja_character_link_keeps_its_query() {
        let query = "account=Brainwar-1546&name=Brain%25E3%2586%258D&overview=mirage&type=exp";
        assert_eq!(
            found(&format!("pob://poeninja/overview/code?{query}")),
            Some((
                Game::Poe1,
                format!("https://poe.ninja/poe1/pob/raw/overview/code?{query}"),
                format!("https://poe.ninja/poe1/pob/overview/code?{query}"),
            ))
        );
        assert_eq!(
            found("pob://poeninja/overview/code?account=a-1&name=B&overview=covens&type=exp#i=0")
                .map(|(_, url, _)| url),
            Some(
                "https://poe.ninja/poe1/pob/raw/overview/code?account=a-1&name=B&overview=covens&type=exp"
                    .to_owned()
            )
        );
        assert_eq!(
            found("pob2://poeninja/profile/code/a-1/standard/%E6%B3%B0").map(|(_, url, _)| url),
            Some("https://poe.ninja/poe2/pob/raw/profile/code/a-1/standard/%E6%B3%B0".to_owned())
        );
    }

    #[test]
    fn a_query_goes_after_the_raw_suffix_of_a_site() {
        assert_eq!(
            found("pob://pobcodes/abc?ref=x").map(|(_, url, link)| (url, link)),
            Some((
                "https://api.pob.codes/abc/raw?ref=x".to_owned(),
                "https://pob.codes/b/abc?ref=x".to_owned(),
            ))
        );
    }

    #[test]
    fn each_scheme_has_the_sites_of_its_game() {
        assert!(found("pob://poedb/x").is_some());
        assert!(found("pob2://poedb/x").is_none());
        assert!(found("pob2://poe2db/x").is_some());
        assert!(found("pob://poe2db/x").is_none());
    }

    #[test]
    fn other_texts_are_not_protocol_links_and_unknown_sites_are_not_found() {
        assert!(find_protocol_link("https://pobb.in/abc").is_none());
        assert!(find_protocol_link("eNrtVdtu").is_none());
        for uri in [
            "pob://example/abc",
            "pob://pobbin",
            "pob://pobbin/",
            "pob://POBBin/abc",
        ] {
            assert!(matches!(find_protocol_link(uri), Some(Err(_))), "{uri}");
        }
    }

    #[test]
    fn a_path_that_leaves_the_site_or_breaks_the_address_is_an_error() {
        for uri in [
            "pob://pobbin/../abc",
            "pob://pobbin/a/%2e%2e/abc",
            "pob://pobbin/a%2Fb",
            "pob://pobbin/a%5cb",
            "pob://pobbin/a//b",
            "pob://pobbin/a b",
            "pob://pobbin/a@evil.example",
            "pob://pobbin/a%zz",
            "pob://poeninja/overview/code?name=a b",
            "pob://poeninja/overview/code?name=a\"b",
            "pob://poeninja/overview/code?name=%2",
        ] {
            assert!(matches!(find_protocol_link(uri), Some(Err(_))), "{uri}");
        }
    }
}
