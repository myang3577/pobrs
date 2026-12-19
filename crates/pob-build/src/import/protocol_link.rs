//! Links of the `pob:` and `pob2:` protocol handler of upstream `BuildSiteTools.lua`, such as
//! `pob://pobbin/<id>`. A build site page opens them to send a build to the app.

use pob_core::Game;

use crate::BuildError;

/// A site of the protocol handler: the `id` of upstream `buildSites.websiteList` and its links.
struct ProtocolSite {
    game: Game,
    /// Upstream `id`, in lower case as upstream matches it.
    id: &'static str,
    /// Upstream `linkURL` up to the build ID: the link that a save writes as `importLink`.
    link: &'static str,
    /// The page whose raw build code upstream `downloadURL` reads, up to the build ID.
    page: &'static str,
}

const fn site(game: Game, id: &'static str, link: &'static str) -> ProtocolSite {
    ProtocolSite {
        game,
        id,
        link,
        page: link,
    }
}

/// `buildSites.websiteList` of both games.
const PROTOCOL_SITES: [ProtocolSite; 16] = [
    site(Game::Poe1, "maxroll", "https://maxroll.gg/poe/pob/"),
    site(Game::Poe1, "pobcodes", "https://pob.codes/b/"),
    site(Game::Poe1, "pobbin", "https://pobb.in/"),
    site(Game::Poe1, "poeninja", "https://poe.ninja/poe1/pob/"),
    site(Game::Poe1, "pastebin", "https://pastebin.com/"),
    ProtocolSite {
        page: "https://pastebinp.com/",
        ..site(Game::Poe1, "pastebinproxy", "https://pastebin.com/")
    },
    site(Game::Poe1, "rentry", "https://rentry.co/"),
    site(Game::Poe1, "poedb", "https://poedb.tw/pob/"),
    site(Game::Poe2, "maxroll", "https://maxroll.gg/poe2/pob/"),
    site(Game::Poe2, "pobcodes", "https://pob.codes/b/"),
    site(Game::Poe2, "pobbin", "https://pobb.in/"),
    site(Game::Poe2, "poeninja", "https://poe.ninja/poe2/pob/"),
    site(Game::Poe2, "poe2db", "https://poe2db.tw/pob/"),
    site(Game::Poe2, "pastebin", "https://pastebin.com/"),
    ProtocolSite {
        page: "https://pastebinp.com/",
        ..site(Game::Poe2, "pastebinproxy", "https://pastebin.com/")
    },
    site(Game::Poe2, "rentry", "https://rentry.co/"),
];

/// A protocol handler link, as build site links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProtocolLink {
    /// Game of the scheme: `pob:` for `PoE` 1, `pob2:` for `PoE` 2.
    pub(super) game: Game,
    /// The build site page that has the build code.
    pub(super) page: String,
    /// The link that a save writes as `importLink`.
    pub(super) link: String,
}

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

/// Returns the build site links of a protocol link, as upstream `ParseImportLinkFromURI` and
/// `DownloadBuild` read `^pob:[/\\]*<id>[/\\]+(.+)`. `None` when the text is not a protocol link.
/// An error when its site is not known.
pub(super) fn find_protocol_link(uri: &str) -> Option<Result<ProtocolLink, BuildError>> {
    let (game, rest) = split_scheme(uri)?;
    let rest = rest.trim_start_matches(is_separator);
    let found = PROTOCOL_SITES
        .iter()
        .filter(|site| site.game == game)
        .find_map(|site| {
            let id = rest.strip_prefix(site.id)?;
            let id = id
                .strip_prefix(is_separator)?
                .trim_start_matches(is_separator);
            (!id.is_empty()).then(|| ProtocolLink {
                game,
                page: format!("{}{id}", site.page),
                link: format!("{}{id}", site.link),
            })
        });
    Some(found.ok_or_else(|| {
        BuildError::InvalidInput("this protocol link has no known build site".to_owned())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(uri: &str) -> Option<(Game, String, String)> {
        find_protocol_link(uri)
            .and_then(Result::ok)
            .map(|link| (link.game, link.page, link.link))
    }

    /// The expected links are the `linkURL` results of upstream `ParseImportLinkFromURI`.
    #[test]
    fn protocol_links_give_the_import_links_of_upstream() {
        let pobb = |game| {
            Some((
                game,
                "https://pobb.in/abc".to_owned(),
                "https://pobb.in/abc".to_owned(),
            ))
        };
        assert_eq!(found("pob://pobbin/abc"), pobb(Game::Poe1));
        assert_eq!(found("pob:pobbin\\abc"), pobb(Game::Poe1));
        assert_eq!(found("pob2://pobbin/abc"), pobb(Game::Poe2));
        assert_eq!(
            found("pob2://poeninja/x1").map(|(_, _, link)| link),
            Some("https://poe.ninja/poe2/pob/x1".to_owned())
        );
        assert_eq!(
            found("pob://pastebinproxy/Ab12"),
            Some((
                Game::Poe1,
                "https://pastebinp.com/Ab12".to_owned(),
                "https://pastebin.com/Ab12".to_owned(),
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
}
