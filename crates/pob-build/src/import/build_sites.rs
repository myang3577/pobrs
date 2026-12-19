//! The build sites of upstream `BuildSiteTools.lua` and the addresses of their raw build codes.

use pob_core::Game;

use super::build_link::HTTPS;

/// Characters that a part of a build link can have. The rest can change the meaning of a URL.
const PART_PUNCTUATION: [char; 4] = ['-', '_', '.', '~'];

/// A build site and the address of its raw build codes.
pub(super) struct BuildSite {
    /// Name that the user sees.
    pub(super) label: &'static str,
    /// Game of the site list that has this link. `None` when both lists have it.
    pub(super) game: Option<Game>,
    /// Hosts of the links.
    pub(super) hosts: &'static [&'static str],
    /// Paths of the links, up to the build ID.
    paths: &'static [&'static str],
    /// Address of the raw code, up to the build ID.
    pub(super) raw_prefix: &'static str,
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
pub(super) const BUILD_SITES: [BuildSite; 11] = [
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
    pub(super) fn raw_url(&self, host: &str, path: &str) -> Option<String> {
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
