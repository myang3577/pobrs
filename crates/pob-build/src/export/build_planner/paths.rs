//! File paths of build planner files (`BuildExportPoE2.BuildPath`, `LoadoutPath`, and
//! `DisplayPath`). Paths are text, as upstream builds them, with the separator of the home
//! directory.

use crate::game_data::tree_versions::tree_version_label;

/// Part of the default directory after the home directory.
const DEFAULT_DIR_PARTS: [&str; 4] = ["Documents", "My Games", "Path of Exile 2", "BuildPlanner"];

fn separator(path: &str) -> char {
    if path.contains('\\') { '\\' } else { '/' }
}

/// `name` with the characters that file names cannot have replaced by `-`. An empty name is
/// `Unnamed`.
fn safe_file_name(name: &str) -> String {
    let name = if name.is_empty() { "Unnamed" } else { name };
    name.chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                || c.is_ascii_control()
            {
                '-'
            } else {
                c
            }
        })
        .collect()
}

/// ` [0.5]` for the tree version `0_5`.
fn tree_version_suffix(tree_version: &str) -> String {
    format!(" [{}]", tree_version_label(tree_version))
}

/// The directory part of `path` with its last separator, or `None` when it has no separator.
fn directory(path: &str) -> Option<&str> {
    path.rfind(['/', '\\']).map(|at| &path[..=at])
}

/// The directory that the game reads build planner files from, in the home directory `home`.
#[must_use]
pub fn build_planner_default_dir(home: &str) -> String {
    let sep = separator(home);
    let mut dir = home.to_owned();
    for part in DEFAULT_DIR_PARTS {
        dir.push(sep);
        dir.push_str(part);
    }
    dir.push(sep);
    dir
}

/// The path of the file of the build `name`: in the directory of `current`, or in the default
/// directory when there is no current path.
#[must_use]
pub fn build_planner_path(
    name: &str,
    tree_version: Option<&str>,
    current: Option<&str>,
    default_dir: &str,
) -> String {
    let dir = current.map_or(default_dir, |path| directory(path).unwrap_or(""));
    let suffix = tree_version.map_or_else(String::new, tree_version_suffix);
    format!("{dir}{}{suffix}.build", safe_file_name(name))
}

/// The end of `stem` that is a tree version suffix such as ` [0.5]`.
fn version_suffix_at(stem: &str) -> Option<usize> {
    let inner = stem.strip_suffix(']')?;
    let open = inner.rfind(" [")?;
    let (major, minor) = inner[open + 2..].split_once('.')?;
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    (digits(major) && digits(minor)).then_some(open)
}

/// The path of the file of one loadout: the loadout name goes before the tree version suffix
/// and the extension, for example `My Build - Leveling [0.5].build`.
#[must_use]
pub fn build_planner_loadout_path(
    base_path: &str,
    loadout_name: &str,
    tree_version: Option<&str>,
) -> String {
    let (stem, ext) = base_path
        .rfind('.')
        .filter(|&at| !base_path[at + 1..].contains(['/', '\\']))
        .map_or((base_path, ""), |at| base_path.split_at(at));
    let (stem, own_suffix) = version_suffix_at(stem).map_or((stem, ""), |at| stem.split_at(at));
    let suffix = tree_version.map_or_else(|| own_suffix.to_owned(), tree_version_suffix);
    format!("{stem} - {}{suffix}{ext}", safe_file_name(loadout_name))
}

/// The shown form of `path`: the part after the directory of the game, or the last part.
#[must_use]
pub fn build_planner_display_path(path: &str, default_dir: &str) -> String {
    let sep = separator(default_dir);
    let is_default = path
        .get(..default_dir.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(default_dir));
    if is_default {
        let file_name = &path[default_dir.len()..];
        let file_part = if file_name.is_empty() {
            String::new()
        } else {
            format!("{sep}{file_name}")
        };
        return format!("...{sep}Path of Exile 2{sep}BuildPlanner{file_part}");
    }
    let trimmed = path.trim_end_matches(['/', '\\']);
    let last = trimmed.rsplit(['/', '\\']).next().unwrap_or("");
    format!("...{sep}{last}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIR: &str = "/home/exile/Documents/My Games/Path of Exile 2/BuildPlanner/";

    /// The expected values are the results of the upstream functions.
    #[test]
    fn paths_are_those_of_upstream() {
        assert_eq!(build_planner_default_dir("/home/exile"), DIR);
        assert_eq!(
            build_planner_default_dir("C:\\Users\\exile"),
            "C:\\Users\\exile\\Documents\\My Games\\Path of Exile 2\\BuildPlanner\\"
        );
        assert_eq!(
            build_planner_path("Unnamed Build", Some("0_5"), None, DIR),
            format!("{DIR}Unnamed Build [0.5].build")
        );
        assert_eq!(
            build_planner_path("a/b:c?", None, Some("/tmp/x/old.build"), DIR),
            "/tmp/x/a-b-c-.build"
        );
        assert_eq!(
            build_planner_path("", None, Some("old"), DIR),
            "Unnamed.build"
        );
    }

    #[test]
    fn loadout_paths_are_those_of_upstream() {
        let path = |base, name, version| build_planner_loadout_path(base, name, version);
        assert_eq!(
            path("/b/My Build [0.5].build", "Map {1}", Some("0_4")),
            "/b/My Build - Map {1} [0.4].build"
        );
        assert_eq!(
            path("/b/My Build [0.5].build", "Boss", None),
            "/b/My Build - Boss [0.5].build"
        );
        assert_eq!(path("/b.d/My Build", "x/y", None), "/b.d/My Build - x-y");
    }

    #[test]
    fn display_paths_are_those_of_upstream() {
        assert_eq!(
            build_planner_display_path(&format!("{DIR}A [0.5].build"), DIR),
            ".../Path of Exile 2/BuildPlanner/A [0.5].build"
        );
        assert_eq!(
            build_planner_display_path(DIR, DIR),
            ".../Path of Exile 2/BuildPlanner"
        );
        assert_eq!(build_planner_display_path("/tmp/out/", DIR), ".../out");
    }
}
