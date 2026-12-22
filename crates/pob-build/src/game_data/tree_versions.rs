//! Display names, order, and official URL paths of passive tree versions, as upstream
//! `GameVersions.lua` lists them. A version is `<major>_<minor>`, and a `PoE` 1 version can end
//! in the variant `_ruthless`, `_alternate`, or `_ruthless_alternate`.

use std::cmp::Ordering;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use crate::evaluate::active_spec;

/// The tree of a loaded spec without a version (upstream `defaultTreeVersion`): the first tree of
/// the builds with several trees.
#[must_use]
pub(crate) const fn unversioned_spec_tree(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "3_6",
        Game::Poe2 => "0_1",
    }
}

/// The `<major>_<minor>` release of `version` and its variant (`""` for none).
fn split(version: &str) -> (&str, &str) {
    let version = version.trim();
    let release_end = version
        .match_indices('_')
        .nth(1)
        .map_or(version.len(), |(at, _)| at);
    let (release, variant) = version.split_at(release_end);
    (release, variant.trim_start_matches('_'))
}

/// Whether `version` is a `PoE` 1 Ruthless tree, such as `3_30_ruthless` or
/// `3_28_ruthless_alternate`.
fn is_ruthless_tree_version(version: &str) -> bool {
    split(version)
        .1
        .split('_')
        .any(|part| part.eq_ignore_ascii_case("ruthless"))
}

/// Whether `doc` uses the Ruthless rules: a `PoE` 1 build whose active passive tree is a Ruthless
/// tree.
#[must_use]
pub(crate) fn is_ruthless_build(doc: &BuildDocument) -> bool {
    doc.game == Game::Poe1
        && active_spec(doc)
            .and_then(|spec| spec.tree_version.as_deref())
            .is_some_and(is_ruthless_tree_version)
}

/// The display name of `version` (upstream `treeVersions[version].display`): `3.25` for `3_25`
/// and `3.25 (ruthless alternate)` for `3_25_ruthless_alternate`.
#[must_use]
pub(crate) fn tree_version_label(version: &str) -> String {
    let (release, variant) = split(version);
    let release = release.replace('_', ".");
    if variant.is_empty() {
        release
    } else {
        format!("{release} ({})", variant.replace('_', " "))
    }
}

/// The path of `version` in an official passive skill tree URL (upstream
/// `treeVersions[version].url`): `3.30.0` for `3_30`, `ruthless-alternate` for a ruthless
/// alternate tree, and `2.6.2` for `2_6`.
#[must_use]
pub(crate) fn tree_url_path(version: &str) -> String {
    match split(version) {
        ("2_6", "") => "2.6.2".to_owned(),
        (release, "") => format!("{}.0", release.replace('_', ".")),
        (_, variant) => variant.replace('_', "-"),
    }
}

/// The version of the path of an official passive skill tree URL, the inverse of
/// [`tree_url_path`] as upstream `validateTreeVersion` reads it: `3_15` for `3.15.0`, and the
/// variant of `target` for a name, such as `3_30_ruthless_alternate` for `ruthless-alternate`.
#[must_use]
pub(crate) fn tree_url_path_version(path: &str, target: &str) -> Option<String> {
    if !path.is_empty() && path.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
        return Some(format!("{target}_{}", path.replace('-', "_")));
    }
    let mut parts = path.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    Some(format!("{major}_{minor}"))
}

/// `target` with the variant of `version`, such as `3_30_ruthless` for `3_22_ruthless`, as upstream
/// `TreeTab:ConvertToVersion` tries it without `ignoreTreeSubType`. `None` when `version` has no
/// variant or `target` has one.
#[must_use]
pub(crate) fn with_variant_of(target: &str, version: &str) -> Option<String> {
    let (_, variant) = split(version);
    let (_, target_variant) = split(target);
    (!variant.is_empty() && target_variant.is_empty())
        .then(|| format!("{}_{variant}", target.trim()))
}

/// The order of upstream `treeVersionList`: by release, and in a release the ruthless, ruthless
/// alternate, and alternate trees before the main tree.
#[must_use]
pub(crate) fn compare_tree_versions(a: &str, b: &str) -> Ordering {
    fn key(version: &str) -> (Vec<u32>, usize) {
        let (release, variant) = split(version);
        let numbers = release
            .split('_')
            .map(|part| part.parse().unwrap_or(u32::MAX))
            .collect();
        let rank = ["ruthless", "ruthless_alternate", "alternate", ""]
            .iter()
            .position(|known| *known == variant)
            .unwrap_or(usize::MAX);
        (numbers, rank)
    }
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::{
        compare_tree_versions, is_ruthless_tree_version, tree_url_path, tree_url_path_version,
        tree_version_label, with_variant_of,
    };

    #[test]
    fn a_ruthless_tree_has_ruthless_in_its_variant() {
        for (version, ruthless) in [
            ("3_30_ruthless", true),
            ("3_28_ruthless_alternate", true),
            ("3_30", false),
            ("3_25_alternate", false),
        ] {
            assert_eq!(is_ruthless_tree_version(version), ruthless, "{version}");
        }
    }

    #[test]
    fn labels_and_urls_follow_upstream_game_versions() {
        let cases = [
            ("2_6", "2.6", "2.6.2"),
            ("3_9", "3.9", "3.9.0"),
            ("3_30", "3.30", "3.30.0"),
            ("3_22_ruthless", "3.22 (ruthless)", "ruthless"),
            ("3_25_alternate", "3.25 (alternate)", "alternate"),
            (
                "3_28_ruthless_alternate",
                "3.28 (ruthless alternate)",
                "ruthless-alternate",
            ),
            ("0_5", "0.5", "0.5.0"),
        ];
        for (version, label, url) in cases {
            assert_eq!(tree_version_label(version), label);
            assert_eq!(tree_url_path(version), url);
        }
    }

    #[test]
    fn url_paths_read_back_as_upstream_validate_tree_version() {
        let cases = [
            ("3.15.0", Some("3_15")),
            ("3.30.1", Some("3_30")),
            ("ruthless", Some("3_30_ruthless")),
            ("ruthless-alternate", Some("3_30_ruthless_alternate")),
            ("alternate", Some("3_30_alternate")),
            ("AAAA", None),
            ("", None),
        ];
        for (path, version) in cases {
            assert_eq!(
                tree_url_path_version(path, "3_30").as_deref(),
                version,
                "{path}"
            );
        }
    }

    #[test]
    fn the_variant_of_a_version_applies_to_a_plain_target() {
        assert_eq!(
            with_variant_of("3_30", "3_22_ruthless").as_deref(),
            Some("3_30_ruthless")
        );
        assert_eq!(
            with_variant_of("3_30", "3_25_ruthless_alternate").as_deref(),
            Some("3_30_ruthless_alternate")
        );
        assert_eq!(with_variant_of("3_30", "3_25"), None);
        assert_eq!(with_variant_of("3_30_ruthless", "3_25_alternate"), None);
    }

    #[test]
    fn versions_sort_in_the_order_of_upstream_tree_version_list() {
        let mut versions = [
            "3_30",
            "3_9",
            "3_25",
            "3_25_alternate",
            "3_10",
            "3_25_ruthless_alternate",
            "2_6",
            "3_25_ruthless",
        ];
        versions.sort_by(|a, b| compare_tree_versions(a, b));
        assert_eq!(
            versions,
            [
                "2_6",
                "3_9",
                "3_10",
                "3_25_ruthless",
                "3_25_ruthless_alternate",
                "3_25_alternate",
                "3_25",
                "3_30"
            ]
        );
    }
}
