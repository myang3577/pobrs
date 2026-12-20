//! Display names, order, and official URL paths of passive tree versions, as upstream
//! `GameVersions.lua` lists them. A version is `<major>_<minor>`, and a `PoE` 1 version can end
//! in the variant `_ruthless`, `_alternate`, or `_ruthless_alternate`.

use std::cmp::Ordering;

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
    use super::{compare_tree_versions, tree_url_path, tree_version_label};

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
