//! Parses one `.csd` file into a stat description scope, as upstream `Export/Scripts/statdesc.lua`
//! writes `Data/StatDescriptions/<name>.lua`. Unlike the modifier describer, it keeps an
//! `include` as the parent scope, keeps `no_description` stats as descriptions, and joins a stat
//! list line that it cannot read with the next line.

use pob_core::Game;

use crate::extract::descriptions::csd::{Limit, Variant, csd_folder, csd_lines};
use crate::extract::descriptions::csd_line;
use crate::stat_descriptions::{
    StatDescription, StatDescriptionScope, StatDescriptionVariant, StatLimit, StatTransform,
};

/// The parsed file. `parent` is the name of the included file, before
/// [`super::files::scope_name`].
pub(super) struct ScopeFile {
    pub(super) parent: Option<String>,
    pub(super) scope: StatDescriptionScope,
}

/// The parse state of upstream `processLine`.
#[derive(Default)]
struct Cursor {
    /// The description that a stat list line gives stats to. `None` before the first
    /// `description` line.
    current: Option<usize>,
    has_stats: bool,
    /// Whether variant lines belong to the current description (upstream `curLang`). A `lang`
    /// line ends the default language.
    in_default_lang: bool,
    /// A line that did not read as a stat list, joined with the next line.
    prepend: String,
}

/// Parses the text of a `.csd` file.
///
/// # Errors
///
/// Returns an error for a line that upstream cannot read.
pub(super) fn parse_scope_file(text: &str, game: Game) -> Result<ScopeFile, String> {
    let mut file = ScopeFile {
        parent: None,
        scope: StatDescriptionScope::default(),
    };
    let mut cursor = Cursor::default();
    for raw in csd_lines(text) {
        let line = std::mem::take(&mut cursor.prepend) + raw;
        file.process_line(&line, game, &mut cursor)?;
    }
    Ok(file)
}

impl ScopeFile {
    fn process_line(&mut self, line: &str, game: Game, cursor: &mut Cursor) -> Result<(), String> {
        let scope = &mut self.scope;
        if let Some(parent) = include_parent(line, game) {
            self.parent = Some(parent);
        } else if let Some(stat) = csd_line::no_description(line) {
            scope.descriptions.push(StatDescription {
                stats: vec![stat.to_owned()],
                variants: Vec::new(),
            });
            scope
                .stat_index
                .insert(stat.to_owned(), scope.descriptions.len() - 1);
        } else if csd_line::is_description_header(line) {
            scope.descriptions.push(StatDescription::default());
            cursor.current = Some(scope.descriptions.len() - 1);
            cursor.has_stats = false;
            cursor.in_default_lang = true;
        } else if !cursor.has_stats {
            let Some(stats) = csd_line::stat_list(line) else {
                line.clone_into(&mut cursor.prepend);
                return Ok(());
            };
            // Upstream indexes the stats to the last description, which is the current one
            // unless a `no_description` line came between.
            let last = scope
                .descriptions
                .len()
                .checked_sub(1)
                .ok_or_else(|| format!("stat list before the first description: '{line}'"))?;
            for stat in &stats {
                scope.stat_index.insert(stat.clone(), last);
            }
            if let Some(current) = cursor.current {
                scope.descriptions[current].stats = stats;
            }
            cursor.has_stats = true;
        } else if csd_line::is_lang_header(line) {
            cursor.in_default_lang = false;
        } else if cursor.in_default_lang
            && !line.contains("table_only")
            && let Some(current) = cursor.current
            && let Some(variant) = csd_line::variant(line, game)?
        {
            scope.descriptions[current]
                .variants
                .push(export_variant(variant, game, line)?);
        }
        Ok(())
    }
}

/// The parent of `line:match('include "Metadata/StatDescriptions/(.+)%.csd"$')`. `PoE` 2 names a
/// parent in a skill folder `<folder>_statset_<n>`, as it names the file of that scope.
fn include_parent(line: &str, game: Game) -> Option<String> {
    let key = format!("include \"{}", csd_folder(game));
    let start = line.find(&key)? + key.len();
    let name = line[start..].strip_suffix(".csd\"")?;
    if name.is_empty() {
        return None;
    }
    Some(match game {
        Game::Poe1 => name.to_owned(),
        Game::Poe2 => name.replace('\\', "/").replace("/statset", "_statset"),
    })
}

fn export_variant(
    variant: Variant,
    game: Game,
    line: &str,
) -> Result<StatDescriptionVariant, String> {
    let limits = variant
        .limits
        .into_iter()
        .map(|limit| match limit {
            Limit::Not(value) => StatLimit::Not {
                not: f64::from(value),
            },
            Limit::Range(min, max) => StatLimit::Range(min.map(f64::from), max.map(f64::from)),
        })
        .collect();
    // A value function with a text argument, such as `reminderstring`, changes no value.
    let transforms = variant
        .ops
        .into_iter()
        .filter_map(|op| {
            let index = op.stat_index?;
            Some(
                index
                    .checked_sub(1)
                    .map(|stat| StatTransform { name: op.key, stat })
                    .ok_or_else(|| format!("value function of stat 0 in '{line}'")),
            )
        })
        .collect::<Result<_, _>>()?;
    let text = read_lua_escapes(&csd_line::scope_text(game, &variant.text))
        .map_err(|err| format!("{err} in '{line}'"))?;
    Ok(StatDescriptionVariant {
        limits,
        text,
        transforms,
        gem_quality: variant.gem_quality,
        reminder_ids: variant.reminder_ids,
    })
}

/// The text that upstream reads from its `.lua` file. `writeLuaTable` writes the text in quotes
/// and escapes only line breaks and quotes, so Lua reads each backslash of the text as an escape:
/// `\n` becomes a line break.
fn read_lua_escapes(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let escape = chars.next().ok_or("text ends with a backslash")?;
        match escape {
            'a' => out.push('\u{7}'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'n' | '\n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'v' => out.push('\u{b}'),
            '\\' | '"' | '\'' => out.push(escape),
            '0'..='9' => {
                let mut value = escape.to_digit(10).unwrap_or_default();
                for _ in 0..2 {
                    match chars.peek().and_then(|next| next.to_digit(10)) {
                        Some(digit) => {
                            value = value * 10 + digit;
                            let _ = chars.next();
                        }
                        None => break,
                    }
                }
                let byte = u8::try_from(value)
                    .ok()
                    .filter(u8::is_ascii)
                    .ok_or_else(|| format!("escape \\{value} is not an ASCII byte"))?;
                out.push(char::from(byte));
            }
            other => return Err(format!("invalid Lua escape \\{other}")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
