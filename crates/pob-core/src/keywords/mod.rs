//! The keyword glossary of a game (`KeywordPopups` of the game client): the definition of each
//! keyword and the keywords in text.

mod markup;
mod matcher;

#[cfg(test)]
mod markup_tests;
#[cfg(test)]
mod matcher_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use rustc_hash::FxHashMap;
use serde::Deserialize;

use self::matcher::AliasMatcher;
use crate::Game;

/// The keyword definitions of one game and the aliases that mark keywords in text.
#[derive(Debug, Clone)]
pub struct KeywordGlossary {
    game: Game,
    keywords: Vec<Keyword>,
    index: FxHashMap<String, usize>,
    matcher: AliasMatcher,
}

/// The definition of one keyword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyword {
    /// The `KeywordPopups` id, for example `Ignite`.
    pub id: String,
    /// The shown name, for example `Ignite`.
    pub name: String,
    /// The description, split into text and links to other keywords.
    pub segments: Vec<Segment>,
}

/// A part of the description of a keyword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Plain text.
    Text(String),
    /// A link to the keyword `id`, shown as `label`.
    Link {
        /// The id of the linked keyword.
        id: String,
        /// The shown text of the link.
        label: String,
    },
}

/// A keyword in text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeywordSpan {
    /// The byte range of the keyword in the text.
    pub range: Range<usize>,
    /// The id of the keyword.
    pub id: String,
}

/// Why a keyword glossary did not load.
#[derive(Debug)]
pub enum KeywordGlossaryError {
    /// The JSON is not a keyword glossary.
    Json(serde_json::Error),
    /// The description of `keyword` links to `link`, which is not a keyword of the glossary.
    UnknownLink {
        /// The keyword whose description has the link.
        keyword: String,
        /// The id of the link.
        link: String,
    },
    /// `alias` leads to `id`, which is not a keyword of the glossary.
    UnknownAlias {
        /// The alias.
        alias: String,
        /// The id that the alias leads to.
        id: String,
    },
}

impl fmt::Display for KeywordGlossaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid keyword glossary: {error}"),
            Self::UnknownLink { keyword, link } => {
                write!(f, "keyword '{keyword}' links to unknown keyword '{link}'")
            }
            Self::UnknownAlias { alias, id } => {
                write!(f, "alias '{alias}' leads to unknown keyword '{id}'")
            }
        }
    }
}

impl std::error::Error for KeywordGlossaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::UnknownLink { .. } | Self::UnknownAlias { .. } => None,
        }
    }
}

/// `keywords-<game>.json`, the export of the keyword glossary.
#[derive(Deserialize)]
struct GlossaryFile {
    game: Game,
    keywords: BTreeMap<String, KeywordEntry>,
    aliases: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct KeywordEntry {
    name: String,
    description: String,
}

impl KeywordGlossary {
    /// Reads the glossary of `keywords-<game>.json`.
    ///
    /// # Errors
    ///
    /// Returns an error if `json` is not a glossary, or if a link or an alias leads to a keyword
    /// that the glossary does not have.
    pub fn from_json(json: &str) -> Result<Self, KeywordGlossaryError> {
        let file: GlossaryFile = serde_json::from_str(json).map_err(KeywordGlossaryError::Json)?;
        let keywords: Vec<Keyword> = file
            .keywords
            .into_iter()
            .map(|(id, entry)| Keyword {
                segments: markup::parse_segments(&entry.description),
                id,
                name: entry.name,
            })
            .collect();
        let index: FxHashMap<String, usize> = keywords
            .iter()
            .enumerate()
            .map(|(at, keyword)| (keyword.id.clone(), at))
            .collect();
        for keyword in &keywords {
            for segment in &keyword.segments {
                if let Segment::Link { id, .. } = segment
                    && !index.contains_key(id)
                {
                    return Err(KeywordGlossaryError::UnknownLink {
                        keyword: keyword.id.clone(),
                        link: id.clone(),
                    });
                }
            }
        }
        let mut aliases = Vec::with_capacity(file.aliases.len());
        for (alias, id) in &file.aliases {
            let &at = index
                .get(id)
                .ok_or_else(|| KeywordGlossaryError::UnknownAlias {
                    alias: alias.clone(),
                    id: id.clone(),
                })?;
            aliases.push((alias.as_str(), at));
        }
        Ok(Self {
            game: file.game,
            matcher: AliasMatcher::new(aliases),
            keywords,
            index,
        })
    }

    /// The game of the glossary.
    #[must_use]
    pub const fn game(&self) -> Game {
        self.game
    }

    /// The keyword `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Keyword> {
        self.index.get(id).map(|&at| &self.keywords[at])
    }

    /// The keywords in `text`, in order. Each is the longest alias at its start that does not
    /// overlap an earlier one. The match ignores case, and a keyword cannot start or end inside a
    /// word.
    #[must_use]
    pub fn spans(&self, text: &str) -> Vec<KeywordSpan> {
        self.matcher
            .find(text)
            .into_iter()
            .map(|found| KeywordSpan {
                range: found.start..found.end,
                id: self.keywords[found.keyword].id.clone(),
            })
            .collect()
    }
}
