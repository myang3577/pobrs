//! Loadouts that the titles of the sets define, like `SyncLoadouts` and `GetLoadoutByName` of
//! upstream `Build.lua`.
//!
//! A tree spec and the item, skill, and config sets with the same title are a loadout. So are the
//! sets that have the same tag in braces, for example `Bossing {2}` and `Boss gear {1,2}`. A kind
//! that has only one set belongs to each loadout.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::default_tree_version;

use crate::game_data::tree_versions::tree_version_label;

/// Title of a set that has none.
pub(super) const DEFAULT_TITLE: &str = "Default";

/// A loadout of the active build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedLoadout {
    /// Name, for example `Bossing {2}`.
    pub name: String,
    /// 1-based position of the tree spec.
    pub tree_spec: u32,
    /// Item set ID.
    pub item_set: u32,
    /// Skill set ID.
    pub skill_set: u32,
    /// Config set ID.
    pub config_set: u32,
    /// True when a `{tag}` linked the sets; false when their titles matched directly.
    pub tagged: bool,
}

impl NamedLoadout {
    /// The tag that links the sets, which is at the end of the name.
    pub(super) fn tag(&self) -> Option<&str> {
        let (_, tag) = self.name.strip_suffix('}')?.rsplit_once('{')?;
        self.tagged.then_some(tag)
    }
}

/// Returns the text in the first braces that has only letters, digits, and commas.
fn tag_group(title: &str) -> Option<&str> {
    title.match_indices('{').find_map(|(start, _)| {
        let (group, _) = title[start + 1..].split_once('}')?;
        let is_group =
            !group.is_empty() && group.chars().all(|c| c == ',' || c.is_ascii_alphanumeric());
        is_group.then_some(group)
    })
}

fn tags(group: &str) -> impl Iterator<Item = &str> {
    group.split(',').filter(|tag| !tag.is_empty())
}

/// Adds `new` to the tags of a title.
pub(super) fn with_tags(title: &str, new: &[&str]) -> String {
    let Some(group) = tag_group(title) else {
        return format!("{title} {{{}}}", new.join(","));
    };
    let mut all: Vec<_> = tags(group).collect();
    for tag in new {
        if !all.contains(tag) {
            all.push(tag);
        }
    }
    title.replacen(
        &format!("{{{group}}}"),
        &format!("{{{}}}", all.join(",")),
        1,
    )
}

/// A title without tags. A title that has only tags becomes the default title.
pub(super) fn without_tags(title: &str) -> String {
    let mut plain = title.trim().to_owned();
    while let Some(group) = tag_group(&plain) {
        plain = untagged_name(&plain, group);
    }
    if plain.is_empty() {
        DEFAULT_TITLE.clone_into(&mut plain);
    }
    plain
}

/// The sets of one kind.
struct Sets {
    /// ID and title of each set.
    sets: Vec<(u32, String)>,
    /// ID of the last set with each tag.
    tagged: BTreeMap<String, u32>,
}

impl Sets {
    fn new(sets: impl Iterator<Item = (u32, String)>) -> Self {
        let sets: Vec<_> = sets.collect();
        let tagged = sets
            .iter()
            .flat_map(|(id, title)| {
                tag_group(title)
                    .into_iter()
                    .flat_map(tags)
                    .map(|tag| (tag.to_owned(), *id))
            })
            .collect();
        Self { sets, tagged }
    }

    /// The first set with this title.
    fn titled(&self, name: &str) -> Option<u32> {
        self.sets
            .iter()
            .find(|(_, title)| title == name)
            .map(|(id, _)| *id)
    }

    /// The set with this tag. The first set goes before it when its title is the loadout name.
    fn with_tag(&self, name: &str, tag: &str) -> Option<u32> {
        let tagged = *self.tagged.get(tag)?;
        Some(match self.sets.first() {
            Some((id, title)) if title == name => *id,
            _ => tagged,
        })
    }

    /// The only set of this kind.
    fn only(&self) -> Option<u32> {
        match self.sets.as_slice() {
            [(id, _)] => Some(*id),
            _ => None,
        }
    }
}

/// The title of a tree spec in upstream lists. A spec of an old tree has its version.
pub(super) fn spec_title(doc: &BuildDocument, index: usize) -> String {
    let spec = &doc.specs[index];
    let title = spec.title.as_deref().unwrap_or(DEFAULT_TITLE);
    match spec.tree_version.as_deref() {
        // The display name of the version in upstream `GameVersions.lua`.
        Some(version) if version != default_tree_version(doc.game) => match doc.game {
            Game::Poe1 => format!("[{}] {title}", tree_version_label(version)),
            Game::Poe2 => format!("[{version}] {title}"),
        },
        _ => title.to_owned(),
    }
}

/// The name of the loadouts of a tree spec with tags, without the tags.
fn untagged_name(title: &str, group: &str) -> String {
    let name = title.replace(&format!("{{{group}}}"), "");
    match name.trim() {
        "" => DEFAULT_TITLE.to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

/// Lists the loadouts of a build: first those by title, then those by tag.
#[must_use]
pub fn named_loadouts(doc: &BuildDocument) -> Vec<NamedLoadout> {
    let titled = |id: u32, title: &Option<String>| {
        (
            id,
            title.clone().unwrap_or_else(|| DEFAULT_TITLE.to_owned()),
        )
    };
    let specs = Sets::new((1..).zip((0..doc.specs.len()).map(|index| spec_title(doc, index))));
    let items = Sets::new(doc.item_sets.iter().map(|set| titled(set.id, &set.title)));
    let skills = Sets::new(doc.skill_sets.iter().map(|set| titled(set.id, &set.title)));
    let configs = Sets::new(doc.config_sets.iter().map(|set| titled(set.id, &set.title)));

    let loadout = |name: String, tagged: bool, find: &dyn Fn(&Sets) -> Option<u32>| {
        let member = |sets: &Sets| sets.only().or_else(|| find(sets));
        Some(NamedLoadout {
            tree_spec: find(&specs)?,
            item_set: member(&items)?,
            skill_set: member(&skills)?,
            config_set: member(&configs)?,
            name,
            tagged,
        })
    };
    let mut by_title = Vec::new();
    let mut by_tag = Vec::new();
    for (index, spec) in doc.specs.iter().enumerate() {
        let plain_title = spec.title.as_deref().unwrap_or(DEFAULT_TITLE);
        if let Some(group) = tag_group(plain_title) {
            for tag in tags(group) {
                let name = format!("{} {{{tag}}}", untagged_name(plain_title, group));
                by_tag.extend(loadout(name.clone(), true, &|sets| {
                    sets.with_tag(&name, tag)
                }));
            }
        } else {
            let name = spec_title(doc, index);
            by_title.extend(loadout(name.clone(), false, &|sets| sets.titled(&name)));
        }
    }
    by_title.append(&mut by_tag);
    // Specs with the same title resolve to the same sets, also when they are not adjacent. A
    // repeated loadout would make a reorder move one spec to two positions.
    let mut unique = Vec::with_capacity(by_title.len());
    for loadout in by_title {
        if !unique.contains(&loadout) {
            unique.push(loadout);
        }
    }
    unique
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// `titles` as elements. The sets have the IDs 10, 20, and so on. `-` has no title, and a title
    /// after `@<version>:` is of another passive tree.
    fn elements(tag: &str, titles: &[&str]) -> String {
        let element = |(title, position): (&&str, u32)| {
            let (version, title) = title
                .strip_prefix('@')
                .and_then(|rest| rest.split_once(':'))
                .unwrap_or((default_tree_version(Game::Poe1), title));
            let title = match title {
                "-" => String::new(),
                title => format!("title=\"{title}\""),
            };
            format!("<{tag} id=\"{position}0\" treeVersion=\"{version}\" {title}/>")
        };
        let elements: Vec<_> = titles.iter().zip(1..).map(element).collect();
        elements.concat()
    }

    /// The loadouts of a build with the titles of its specs and its item, skill, and config sets,
    /// as `name | spec item skill config`.
    fn loadouts(titles: [&[&str]; 4]) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let [specs, items, skills, configs] = titles;
        let doc = BuildDocument::parse(&format!(
            "<PathOfBuilding><Build level=\"1\" className=\"Witch\"/><Tree activeSpec=\"1\">{}</Tree>\
             <Items>{}</Items><Skills>{}</Skills><Config>{}</Config></PathOfBuilding>",
            elements("Spec", specs),
            elements("ItemSet", items),
            elements("SkillSet", skills),
            elements("ConfigSet", configs),
        ))?;
        Ok(named_loadouts(&doc)
            .into_iter()
            .map(|l| {
                format!(
                    "{} | {} {} {} {}",
                    l.name, l.tree_spec, l.item_set, l.skill_set, l.config_set
                )
            })
            .collect())
    }

    /// The expected values are the results of the upstream functions.
    #[test]
    fn sets_with_the_same_title_are_a_loadout() -> TestResult {
        assert_eq!(
            loadouts([&["-"], &["-"], &["-"], &["-"]])?,
            ["Default | 1 10 10 10"]
        );
        assert_eq!(
            loadouts([
                &["Map", "Boss", "Lvl"],
                &["Boss", "Map"],
                &["Map", "Boss"],
                &["x"]
            ])?,
            ["Map | 1 20 10 10", "Boss | 2 10 20 10"]
        );
        assert_eq!(
            loadouts([&["-", "Boss"], &["-", "Boss"], &["-", "Boss"], &["-"]])?,
            ["Default | 1 10 10 10", "Boss | 2 20 20 10"]
        );
        assert_eq!(
            loadouts([&["Map", "Map"], &["Map", "Map"], &["s"], &["c"]])?,
            ["Map | 1 10 10 10"]
        );
        assert_eq!(
            loadouts([&["Other"], &["A", "B"], &["s"], &["c"]])?,
            Vec::<String>::new()
        );
        Ok(())
    }

    /// Upstream lists such a title once per spec. Here a loadout is its sets, and both specs
    /// resolve to the first one, so the list has it once.
    #[test]
    fn specs_with_the_same_title_are_one_loadout_also_when_not_adjacent() -> TestResult {
        assert_eq!(
            loadouts([&["-", "Boss", "-"], &["-", "Boss"], &["s"], &["c"]])?,
            ["Default | 1 10 10 10", "Boss | 2 20 10 10"]
        );
        Ok(())
    }

    #[test]
    fn a_spec_of_an_old_tree_has_its_version_in_the_loadout_name() -> TestResult {
        assert_eq!(
            loadouts([
                &["@3_28:Map", "Map"],
                &["Map", "[3.28] Map"],
                &["s"],
                &["c"]
            ])?,
            ["[3.28] Map | 1 20 10 10", "Map | 2 10 10 10"]
        );
        Ok(())
    }

    #[test]
    fn a_poe2_spec_of_an_old_tree_shows_the_version_as_upstream() -> TestResult {
        let doc = BuildDocument::parse(
            "<PathOfBuilding2><Build level=\"1\" className=\"Witch\"/><Tree activeSpec=\"1\">\
             <Spec treeVersion=\"0_5\"/><Spec treeVersion=\"1_0\"/></Tree>\
             <Items><ItemSet id=\"1\"/></Items><Skills><SkillSet id=\"1\"/></Skills>\
             <Config><ConfigSet id=\"1\"/></Config></PathOfBuilding2>",
        )?;
        let names: Vec<_> = named_loadouts(&doc).into_iter().map(|l| l.name).collect();
        assert_eq!(names, ["[0_5] Default", "Default"]);
        Ok(())
    }

    #[test]
    fn sets_with_the_same_tag_are_a_loadout() -> TestResult {
        assert_eq!(
            loadouts([
                &["Early {1}", "Late {2,3}", "{4}"],
                &["A {1,2}", "B {3}"],
                &["S {1}", "T {2}", "U {3}"],
                &["c"]
            ])?,
            [
                "Early {1} | 1 10 10 10",
                "Late {2} | 2 10 20 10",
                "Late {3} | 2 20 30 10"
            ]
        );
        assert_eq!(
            loadouts([&["T {1,,2}"], &["i {2}", "j {1}"], &["s"], &["c"]])?,
            ["T {1} | 1 20 10 10", "T {2} | 1 10 10 10"]
        );
        assert_eq!(
            loadouts([&["A {1}", "B {1}"], &["i {1}", "j {1}"], &["s"], &["c"]])?,
            ["A {1} | 1 20 10 10", "B {1} | 2 20 10 10"]
        );
        assert_eq!(
            loadouts([
                &["Map {1}"],
                &["Map {1}", "Map"],
                &["Map", "Map {1}"],
                &["c"]
            ])?,
            ["Map {1} | 1 10 20 10"]
        );
        Ok(())
    }

    #[test]
    fn braces_with_other_text_are_not_tags() -> TestResult {
        assert_eq!(
            loadouts([
                &["A {a b}", "B {}", "D {1", "E {Z} tail"],
                &["A {a b}", "E {Z}"],
                &["s"],
                &["c"]
            ])?,
            ["A {a b} | 1 10 10 10", "E  tail {Z} | 4 20 10 10"]
        );
        Ok(())
    }
}
