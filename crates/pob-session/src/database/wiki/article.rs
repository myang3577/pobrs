//! The text of an article without its layout: sections of paragraphs, lists, and tables.

use std::ops::Range;

use percent_encoding::percent_decode_str;
use roxmltree::{Document, Node};

/// The most rows of a table that the app shows. Some tables have thousands.
const MAX_ROWS: usize = 50;
/// The most bytes of the description of an icon that stands for a text.
const MAX_ICON_TEXT: usize = 40;
/// The most columns that a cell can take.
const MAX_COLUMNS: usize = 30;

/// The end of the classes of the popups.
const POPUP_CLASS: &str = "__display";
/// The class of a formula, whose text is LaTeX.
const FORMULA_CLASS: &str = "mwe-math-element";
/// The class of the lines of an item that belong together.
const GROUP_CLASS: &str = "group";
/// The class of a link to a page that the wiki does not have.
const MISSING_PAGE_CLASS: &str = "new";
/// The start of the classes of elements that are not text of the article: the boxes with the item
/// or the passive that the page already shows, the navigation, and the help for authors.
const SKIPPED_CLASSES: &[&str] = &[
    "embedvideo",
    "info-card",
    "infobox",
    "item-box",
    "mw-editsection",
    "navbox",
    "noprint",
    "passive-hover",
    "poe-acquisition-help",
    "reference",
    "toc",
];
const SKIPPED_TAGS: &[&str] = &["figure", "img", "script", "style"];
/// The sections that only make sense on the wiki.
const SKIPPED_SECTIONS: &[&str] = &["References"];

/// An article of a wiki.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiArticle {
    /// The name of the page, which a redirect can change.
    pub title: String,
    /// The sections. The first one is the introduction, without a title.
    pub sections: Vec<WikiSection>,
}

/// A part of an article.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WikiSection {
    /// The title. Empty for the introduction.
    pub title: String,
    /// The text.
    pub blocks: Vec<WikiBlock>,
}

/// A paragraph, a line of a list, or a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WikiBlock {
    /// The title of a part of the section.
    Heading(String),
    /// A paragraph.
    Text(WikiText),
    /// A line of a list. Lists can be inside other lists.
    Item {
        /// The number of lists around the list of the line.
        depth: usize,
        /// The line.
        text: WikiText,
    },
    /// A table.
    Table {
        /// The names of the columns. Empty for a table without them.
        columns: Vec<WikiText>,
        /// The first rows.
        rows: Vec<Vec<WikiText>>,
        /// The number of rows that are only on the wiki.
        more_rows: usize,
    },
}

/// A text with links to other pages of the wiki.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WikiText {
    /// The text.
    pub text: String,
    /// The links, in the order of the text.
    pub links: Vec<WikiLink>,
}

/// A link to a page of the wiki.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiLink {
    /// The bytes of the text that the link has.
    pub range: Range<usize>,
    /// The name of the page.
    pub page: String,
}

impl WikiText {
    /// Adds `text` with each run of white space as one space.
    fn push(&mut self, text: &str) {
        for character in text.chars() {
            if !character.is_whitespace() {
                self.text.push(character);
            } else if !self.text.is_empty() && !self.text.ends_with([' ', '\n']) {
                self.text.push(' ');
            }
        }
    }

    fn break_line(&mut self) {
        self.trim_end();
        if !self.text.is_empty() {
            self.text.push('\n');
        }
    }

    fn trim_end(&mut self) {
        let length = self.text.trim_end().len();
        self.text.truncate(length);
        for link in &mut self.links {
            link.range.end = link.range.end.min(length);
        }
        self.links.retain(|link| !link.range.is_empty());
    }

    /// Adds the text inside `node`, and the name of its page when it is a link.
    fn push_node(&mut self, node: Node<'_, '_>) {
        if let Some(text) = node.text().filter(|_| node.is_text()) {
            self.push(text);
            return;
        }
        if is_skipped(node) {
            return;
        }
        if classes(node).any(|class| class == FORMULA_CLASS) {
            self.push("(formula on the wiki)");
            return;
        }
        if classes(node).any(|class| class == GROUP_CLASS) {
            self.break_line();
            self.push_children(node);
            self.break_line();
            return;
        }
        match node.tag_name().name() {
            "br" | "hr" => self.break_line(),
            "li" | "p" | "div" | "tr" => {
                self.break_line();
                self.push_children(node);
                self.break_line();
            }
            "a" => {
                let start = self.text.len();
                self.push_children(node);
                let range = start..self.text.trim_end().len();
                if let Some(page) = linked_page(node).filter(|_| !range.is_empty()) {
                    self.links.push(WikiLink { range, page });
                }
            }
            _ => self.push_children(node),
        }
    }

    fn push_children(&mut self, node: Node<'_, '_>) {
        for child in node.children() {
            self.push_node(child);
        }
    }

    fn of(node: Node<'_, '_>) -> Self {
        let mut text = Self::default();
        text.push_children(node);
        text.trim_end();
        text
    }

    /// The text of a cell of a table. A cell with only icons has their short descriptions.
    fn of_cell(cell: Node<'_, '_>) -> Self {
        let mut text = Self::of(cell);
        if text.text.is_empty() {
            let icons = cell.descendants().filter_map(|node| node.attribute("alt"));
            let icons = icons.filter(|icon| !icon.is_empty() && icon.len() <= MAX_ICON_TEXT);
            let icons: Vec<_> = icons.collect();
            text.push(&icons.join(", "));
        }
        text
    }
}

fn classes<'a>(node: Node<'a, '_>) -> impl Iterator<Item = &'a str> {
    node.attribute("class")
        .unwrap_or_default()
        .split_whitespace()
}

fn is_skipped(node: Node<'_, '_>) -> bool {
    let has_skipped = |class: &str| {
        class.ends_with(POPUP_CLASS) || SKIPPED_CLASSES.iter().any(|start| class.starts_with(start))
    };
    !node.is_element()
        || SKIPPED_TAGS.contains(&node.tag_name().name())
        || classes(node).any(has_skipped)
}

/// The page that the link `node` opens. `None` for a file, a page for authors, or another site.
fn linked_page(node: Node<'_, '_>) -> Option<String> {
    if classes(node).any(|class| class == MISSING_PAGE_CLASS) {
        return None;
    }
    let path = node.attribute("href")?.strip_prefix("/wiki/")?;
    let name = path.split('#').next().unwrap_or(path);
    let name = percent_decode_str(name).decode_utf8().ok()?;
    // The name of a special page has no space after its colon, such as `File:A.png`.
    let is_special = name
        .split_once(':')
        .is_some_and(|(_, rest)| !rest.starts_with(['_', ' ']));
    let is_article = !name.is_empty() && !is_special;
    is_article.then(|| name.replace('_', " "))
}

impl WikiArticle {
    /// Reads the HTML of the page `title`, which `MediaWiki` writes as valid XML.
    pub(super) fn read(title: String, html: &str) -> Result<Self, roxmltree::Error> {
        let html = format!("<article>{html}</article>");
        let document = Document::parse(&html)?;
        let mut reader = Reader {
            sections: vec![WikiSection::default()],
            text: WikiText::default(),
        };
        reader.read_children(document.root_element());
        let mut sections = reader.sections;
        sections.retain(|section| {
            !section.blocks.is_empty() && !SKIPPED_SECTIONS.contains(&section.title.as_str())
        });
        Ok(Self { title, sections })
    }
}

struct Reader {
    sections: Vec<WikiSection>,
    /// The text outside a paragraph, until the next block.
    text: WikiText,
}

impl Reader {
    fn push(&mut self, block: WikiBlock) {
        if let Some(section) = self.sections.last_mut() {
            section.blocks.push(block);
        }
    }

    fn end_text(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        text.trim_end();
        if !text.text.is_empty() {
            self.push(WikiBlock::Text(text));
        }
    }

    fn read_children(&mut self, node: Node<'_, '_>) {
        for child in node.children() {
            self.read(child);
        }
        self.end_text();
    }

    fn read(&mut self, node: Node<'_, '_>) {
        if node.is_element() && is_skipped(node) {
            return;
        }
        match node.tag_name().name() {
            "hr" => self.end_text(),
            "h1" | "h2" => {
                self.end_text();
                self.sections.push(WikiSection {
                    title: WikiText::of(node).text,
                    blocks: Vec::new(),
                });
            }
            "h3" | "h4" | "h5" | "h6" | "caption" => {
                self.end_text();
                let title = WikiText::of(node).text;
                if !title.is_empty() {
                    self.push(WikiBlock::Heading(title));
                }
            }
            "div" | "p" | "dl" | "dd" | "dt" | "blockquote" | "center" | "section" => {
                self.end_text();
                self.read_children(node);
            }
            "ul" | "ol" => {
                self.end_text();
                self.read_list(node, 0);
            }
            "table" => {
                self.end_text();
                self.read_table(node);
            }
            _ => self.text.push_node(node),
        }
    }

    fn read_list(&mut self, list: Node<'_, '_>, depth: usize) {
        for line in list.children().filter(|node| node.has_tag_name("li")) {
            let is_list = |node: &Node<'_, '_>| matches!(node.tag_name().name(), "ul" | "ol");
            let mut text = WikiText::default();
            for node in line.children().filter(|node| !is_list(node)) {
                text.push_node(node);
            }
            text.trim_end();
            if !text.text.is_empty() {
                self.push(WikiBlock::Item { depth, text });
            }
            for inner in line.children().filter(is_list) {
                self.read_list(inner, depth + 1);
            }
        }
    }

    fn read_table(&mut self, table: Node<'_, '_>) {
        if let Some(caption) = table.children().find(|node| node.has_tag_name("caption")) {
            self.read(caption);
        }
        let is_part =
            |node: &Node<'_, '_>| matches!(node.tag_name().name(), "thead" | "tbody" | "tfoot");
        let parts = table.children().filter(is_part);
        let all: Vec<_> = parts
            .chain([table])
            .flat_map(|part| part.children())
            .filter(|node| node.has_tag_name("tr") && !is_skipped(*node))
            .collect();
        let mut spans = Spans::default();
        let mut rows = all.iter().map(|row| spans.cells(*row)).peekable();
        let is_header = |row: &Node<'_, '_>| cells(*row).all(|cell| cell.has_tag_name("th"));
        let has_header = all.len() > 1 && all.first().is_some_and(is_header);
        let columns = if has_header {
            rows.next().unwrap_or_default()
        } else {
            Vec::new()
        };
        let has_text = |row: &Vec<WikiText>| row.iter().any(|cell| !cell.text.is_empty());
        let mut rows: Vec<_> = rows.filter(has_text).collect();
        if rows.is_empty() {
            return;
        }
        let more_rows = rows.len().saturating_sub(MAX_ROWS);
        rows.truncate(MAX_ROWS);
        self.push(WikiBlock::Table {
            columns,
            rows,
            more_rows,
        });
    }
}

fn cells<'a, 'input>(row: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    row.children()
        .filter(|node| node.has_tag_name("td") || node.has_tag_name("th"))
}

/// The cells that reach from a row into the rows below it.
#[derive(Default)]
struct Spans {
    /// The number of rows that the last cell of each column still takes.
    rows: Vec<usize>,
}

impl Spans {
    /// The cells of `row`. A column that another cell takes has an empty cell, so each text stays
    /// below the name of its column.
    fn cells(&mut self, row: Node<'_, '_>) -> Vec<WikiText> {
        let mut out = Vec::new();
        for cell in cells(row) {
            self.skip_taken(&mut out);
            let span = |name| {
                let span = cell.attribute(name).and_then(|span| span.parse().ok());
                span.unwrap_or(1).max(1)
            };
            let (columns, rows) = (span("colspan").min(MAX_COLUMNS), span("rowspan"));
            for column in 0..columns {
                self.rows.resize(self.rows.len().max(out.len() + 1), 0);
                self.rows[out.len()] = rows - 1;
                out.push(match column {
                    0 => WikiText::of_cell(cell),
                    _ => WikiText::default(),
                });
            }
        }
        self.skip_taken(&mut out);
        out
    }

    fn skip_taken(&mut self, out: &mut Vec<WikiText>) {
        while let Some(rows) = self.rows.get_mut(out.len()).filter(|rows| **rows > 0) {
            *rows -= 1;
            out.push(WikiText::default());
        }
    }
}
