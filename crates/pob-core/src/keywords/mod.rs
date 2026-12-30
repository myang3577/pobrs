//! The keyword glossary of a game (`KeywordPopups` of the game client): the definition of each
//! keyword and the keywords in text. The client marks the keywords in its own lines with links, and
//! only those are keywords here: a name in other text is not one.

mod lines;
mod markup;

#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod markup_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use rustc_hash::FxHashMap;
use serde::Deserialize;

pub use self::lines::fill_placeholders;
use self::lines::{LineKey, LineLink, LinkedLines};
use crate::Game;

/// The keyword definitions of one game and the client lines that link to them.
#[derive(Debug, Clone)]
pub struct KeywordGlossary {
    game: Game,
    keywords: Vec<Keyword>,
    index: FxHashMap<String, usize>,
    lines: LinkedLines,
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
    /// The client line `line` links to `link`, which is not a keyword of the glossary.
    UnknownLineLink {
        /// The line, with its links.
        line: String,
        /// The id of the link.
        link: String,
    },
}

impl fmt::Display for KeywordGlossaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid keyword glossary: {error}"),
            Self::UnknownLink { keyword, link } => {
                write!(f, "keyword '{keyword}' links to unknown keyword '{link}'")
            }
            Self::UnknownLineLink { line, link } => {
                write!(f, "line '{line}' links to unknown keyword '{link}'")
            }
        }
    }
}

impl std::error::Error for KeywordGlossaryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::UnknownLink { .. } | Self::UnknownLineLink { .. } => None,
        }
    }
}

/// `keywords-<game>.json`, the export of the keyword glossary.
#[derive(Deserialize)]
struct GlossaryFile {
    game: Game,
    keywords: BTreeMap<String, KeywordEntry>,
    /// The client lines that have links, with `#` for each value.
    lines: Vec<String>,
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
    /// Returns an error if `json` is not a glossary, or if a link of a description or of a line
    /// leads to a keyword that the glossary does not have.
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
        let mut linked = LinkedLines::default();
        for line in &file.lines {
            let mut text = String::with_capacity(line.len());
            let mut links = Vec::new();
            for segment in markup::parse_segments(line) {
                match segment {
                    Segment::Text(part) => text.push_str(&part),
                    Segment::Link { id, label } => {
                        let Some(&keyword) = index.get(&id) else {
                            return Err(KeywordGlossaryError::UnknownLineLink {
                                line: line.clone(),
                                link: id,
                            });
                        };
                        let start = text.len();
                        text.push_str(&label);
                        links.push(LineLink {
                            range: start..text.len(),
                            keyword,
                        });
                    }
                }
            }
            linked.insert(&text, links);
        }
        Ok(Self {
            game: file.game,
            lines: linked,
            keywords,
            index,
        })
    }

    /// The game of the glossary.
    #[must_use]
    pub const fn game(&self) -> Game {
        self.game
    }

    /// The keywords, sorted by name.
    #[must_use]
    pub fn all(&self) -> Vec<&Keyword> {
        let mut keywords: Vec<&Keyword> = self.keywords.iter().collect();
        keywords.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        keywords
    }

    /// The keyword `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Keyword> {
        self.index.get(id).map(|&at| &self.keywords[at])
    }

    /// The keywords in `text`, in order: the links of each of its lines that is a client line. The
    /// match ignores case and the values of the numbers.
    #[must_use]
    pub fn spans(&self, text: &str) -> Vec<KeywordSpan> {
        self.lines
            .find(text)
            .into_iter()
            .map(|found| KeywordSpan {
                range: found.range,
                id: self.keywords[found.keyword].id.clone(),
            })
            .collect()
    }
}

/// The shown text of the client line `line`, with the labels of its links, as a key. Lines that
/// differ only in case and in the values of their numbers have the same key.
#[must_use]
pub fn line_key(line: &str) -> String {
    let text: String = markup::parse_segments(line)
        .into_iter()
        .map(|segment| match segment {
            Segment::Text(text) => text,
            Segment::Link { label, .. } => label,
        })
        .collect();
    LineKey::new(&text).key
}
