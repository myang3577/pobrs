//! The search of the anoint notables, with the fields of the passive tree search.

use pob_format::search::{LineTest, SearchQuery, SearchSyntax, Subject};

/// The fields of the anoint search: `name:`, `stat:`, and `oil:`, `emotion:`, or `distilled:`
/// for the recipe.
const SYNTAX: SearchSyntax = SearchSyntax {
    fields: &["name", "stat", "oil", "emotion", "distilled"],
    flags: &[],
};

/// The query of the anoint search `text`.
#[must_use]
pub fn anoint_search(text: &str) -> SearchQuery {
    SearchQuery::parse_with(text, &SYNTAX)
}

/// The query of an optional search text. `None` for a query without a word, which keeps every
/// notable.
pub(super) fn optional_search(text: Option<&str>) -> Option<SearchQuery> {
    text.map(anoint_search).filter(|query| !query.is_empty())
}

/// Whether the notable with `name`, stat lines `stats`, and recipe names `recipe` matches
/// `query`.
#[must_use]
pub fn anoint_notable_matches(
    query: &SearchQuery,
    name: &str,
    stats: &[String],
    recipe: &[String],
) -> bool {
    query.matches(&Notable {
        name,
        stats,
        recipe,
    })
}

struct Notable<'a> {
    name: &'a str,
    stats: &'a [String],
    recipe: &'a [String],
}

impl Subject for Notable<'_> {
    fn any_line(&self, field: Option<&'static str>, test: &LineTest) -> bool {
        let name = || test.matches(self.name);
        let stats = || self.stats.iter().any(|line| test.matches(line));
        let recipe = || {
            self.recipe
                .iter()
                .any(|item| test.matches(item) || test.matches(&spaced(item)))
        };
        match field {
            None => name() || stats() || recipe(),
            Some("name") => name(),
            Some("stat") => stats(),
            Some(_) => recipe(),
        }
    }
}

/// A recipe name, such as `GoldenOil`, with a space between its words.
fn spaced(name: &str) -> String {
    let mut text = String::with_capacity(name.len() + 2);
    let mut previous = None;
    for c in name.chars() {
        if c.is_ascii_uppercase() && previous.is_some_and(|p: char| p.is_ascii_lowercase()) {
            text.push(' ');
        }
        text.push(c);
        previous = Some(c);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{anoint_notable_matches, anoint_search};

    #[test]
    fn matches_names_stats_and_recipes_by_field() {
        let stats = vec!["10% increased Fire Damage".to_owned()];
        let recipe = vec!["GoldenOil".to_owned(), "SilverOil".to_owned()];
        let matches = |text: &str| {
            anoint_notable_matches(&anoint_search(text), "Burning Brutality", &stats, &recipe)
        };
        assert!(matches("brutality"));
        assert!(matches("(cold|fire) damage"));
        assert!(matches("oil:\"golden oil\" -name:cold"));
        assert!(matches("stat:/^\\d+% increased/"));
        assert!(!matches("name:fire"));
        assert!(!matches("oil:amber"));
    }
}
