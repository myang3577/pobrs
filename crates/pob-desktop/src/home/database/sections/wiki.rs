//! The article of the wiki about the entry, below its details.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, FontWeight, Global, HighlightStyle, InteractiveText,
    SharedString, StyledText, Task, Window, div, prelude::*, px, relative,
};
use pob_core::Game;
use pob_session::database::DatabaseCategory;
use pob_session::database::wiki::{
    Wiki, WikiArticle, WikiBlock, WikiSection, WikiText, entry_pages, page_entry, wiki_name,
    wiki_url,
};
use rubigo::{Button, IconName, Panel, Theme};
use rustc_hash::FxHashSet;

use super::section_title;
use crate::home::database::DatabasePage;
use crate::home::database::details::toggle;
use crate::widgets::form::{error_banner, muted};

/// How long an entry is open before the page asks for its article, so that the arrow keys do not
/// ask for each entry on their way.
pub(in crate::home::database) const OPEN_TIME: Duration = Duration::from_millis(400);
/// A section with more lines opens only on a click.
const LONG_SECTION: usize = 25;
/// The sections that matter less than the others.
const CLOSED_SECTIONS: &[&str] = &["Version history", "See also"];
/// The most width of a paragraph, for a line length that is easy to read.
const TEXT_WIDTH_PX: f32 = 820.;
const INDENT_PX: f32 = 16.;
/// The least width of a column for each character of its longest text.
const COLUMN_PX: f32 = 5.;
/// The space between two columns.
const COLUMN_GAP_PX: f32 = 12.;

/// The articles of the app.
pub(crate) struct WikiArticles(Arc<Wiki>);

impl Global for WikiArticles {}

impl WikiArticles {
    /// Makes `wiki` the source of the articles of the app.
    pub(crate) fn install(wiki: Arc<Wiki>, cx: &mut App) {
        cx.set_global(Self(wiki));
    }

    /// The articles. `None` when the app has no way to the wikis.
    fn get(cx: &App) -> Option<Arc<Wiki>> {
        Some(Arc::clone(&cx.try_global::<Self>()?.0))
    }
}

/// The article of the entry that shows.
pub(in crate::home::database) struct EntryWiki {
    /// The names that the page can have.
    pages: Vec<String>,
    game: Game,
    state: WikiState,
    /// The sections that are open.
    open: FxHashSet<usize>,
    _task: Task<()>,
}

enum WikiState {
    Loading,
    Missing,
    Failed(String),
    Ready(Arc<WikiArticle>),
}

fn open_at_first(article: &WikiArticle) -> FxHashSet<usize> {
    let lines = |block: &WikiBlock| match block {
        WikiBlock::Table { rows, .. } => rows.len(),
        WikiBlock::Heading(_) | WikiBlock::Text(_) | WikiBlock::Item { .. } => 1,
    };
    let is_open = |section: &WikiSection| {
        !CLOSED_SECTIONS.contains(&section.title.as_str())
            && section.blocks.iter().map(lines).sum::<usize>() <= LONG_SECTION
    };
    let sections = article.sections.iter().enumerate();
    sections
        .filter(|(_, section)| is_open(section))
        .map(|(index, _)| index)
        .collect()
}

impl DatabasePage {
    /// Loads the article of the entry of `category` that shows, unless it shows or loads now.
    pub(in crate::home::database) fn load_wiki(
        &mut self,
        category: DatabaseCategory,
        cx: &Context<Self>,
    ) {
        let game = self.shown.game;
        let Some((wiki, view)) = WikiArticles::get(cx).zip(self.entry_mut()) else {
            return;
        };
        let pages = entry_pages(game, category, &view.row.entry);
        let is_known = view.wiki.as_ref().is_some_and(|wiki| wiki.pages == pages);
        if is_known || pages.is_empty() {
            return;
        }
        view.wiki = Some(EntryWiki::load(wiki, game, pages, OPEN_TIME, cx));
    }

    /// Asks again for the article that did not load.
    fn retry_wiki(&mut self, cx: &mut Context<Self>) {
        let shown = self.entry_mut().and_then(|view| view.wiki.as_mut());
        if let Some((wiki, shown)) = WikiArticles::get(cx).zip(shown) {
            wiki.end_pause(shown.game);
            let pages = shown.pages.clone();
            *shown = EntryWiki::load(wiki, shown.game, pages, Duration::ZERO, cx);
            cx.notify();
        }
    }

    fn toggle_wiki_section(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(wiki) = self.entry_mut().and_then(|view| view.wiki.as_mut()) {
            toggle(&mut wiki.open, index);
            cx.notify();
        }
    }

    /// Opens the entry with the name of the wiki page `page`, else the page in the browser.
    fn open_wiki_link(&mut self, page: &str, window: &mut Window, cx: &mut Context<Self>) {
        let categories = self.shown.categories().iter();
        let entries =
            categories.flat_map(|rows| rows.entries().map(move |entry| (rows.category, entry)));
        let entry = page_entry(self.shown.game, page, entries);
        match entry {
            Some(id) => self.open_entry(id, window, cx),
            None => cx.open_url(&wiki_url(self.shown.game, page)),
        }
    }
}

/// Gets the article with one of the names `pages` after `delay`, and shows it.
fn request(
    wiki: Arc<Wiki>,
    game: Game,
    pages: Vec<String>,
    delay: Duration,
    cx: &Context<DatabasePage>,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        // The task drops this when the user opens another entry.
        let waits = Arc::new(());
        let is_wanted = Arc::downgrade(&waits);
        cx.background_executor().timer(delay).await;
        let request = cx.background_spawn(async move {
            wiki.article(game, &pages, || is_wanted.strong_count() > 0)
        });
        let state = match request.await {
            Ok(Some(article)) => WikiState::Ready(article),
            Ok(None) => WikiState::Missing,
            Err(error) => WikiState::Failed(error.to_string()),
        };
        drop(waits);
        let _ = this.update(cx, |this, cx| {
            if let Some(shown) = this.entry_mut().and_then(|view| view.wiki.as_mut()) {
                if let WikiState::Ready(article) = &state {
                    shown.open = open_at_first(article);
                }
                shown.state = state;
                cx.notify();
            }
        });
    })
}

impl EntryWiki {
    /// Gets the article with one of the names `pages` after `delay`.
    fn load(
        wiki: Arc<Wiki>,
        game: Game,
        pages: Vec<String>,
        delay: Duration,
        cx: &Context<DatabasePage>,
    ) -> Self {
        Self {
            _task: request(wiki, game, pages.clone(), delay, cx),
            pages,
            game,
            state: WikiState::Loading,
            open: FxHashSet::default(),
        }
    }

    /// Whether the text of the section `index` shows.
    pub(in crate::home::database) fn is_open(&self, index: usize) -> bool {
        self.open.contains(&index)
    }

    /// The page that shows, else the one that the wiki most likely has.
    fn page(&self) -> &str {
        match &self.state {
            WikiState::Ready(article) => &article.title,
            _ => self.pages.last().map_or("", String::as_str),
        }
    }

    pub(in crate::home::database) fn render(&self, cx: &Context<DatabasePage>) -> AnyElement {
        let theme = Theme::get(cx);
        let name = wiki_name(self.game);
        let url = wiki_url(self.game, self.page());
        let note = |text: &str| muted(text.to_owned(), cx).into_any_element();
        let body = match &self.state {
            WikiState::Loading => note("Loading..."),
            WikiState::Missing => note("The wiki has no article with this name."),
            WikiState::Failed(error) => div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(10.))
                .child(error_banner(error.clone()))
                .child(
                    Button::new("database-wiki-retry", "Try again")
                        .compact()
                        .on_click(cx.listener(|this, _, _, cx| this.retry_wiki(cx))),
                )
                .into_any_element(),
            WikiState::Ready(article) => self.render_article(article, cx),
        };
        let has_text = matches!(self.state, WikiState::Ready(_));
        Panel::new("From the wiki")
            .icon(IconName::BookOpen, theme.colors.accent)
            .action(
                Button::new("database-wiki-open", format!("Open on {name}"))
                    .compact()
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            )
            .child(
                div()
                    .debug_selector(|| "database-wiki".to_owned())
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(body)
                    .when(has_text, |panel| {
                        let license = format!("Text from {name}, CC BY-NC-SA 3.0");
                        panel.child(muted(license, cx).text_size(theme.text.small))
                    }),
            )
            .into_any_element()
    }

    fn render_article(&self, article: &WikiArticle, cx: &Context<DatabasePage>) -> AnyElement {
        let sections = article.sections.iter().enumerate();
        // The wiki can answer with another article, for example the one of a group of items.
        let is_other = !self
            .pages
            .iter()
            .any(|page| page.eq_ignore_ascii_case(&article.title));
        let title = is_other.then(|| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(article.title.clone())
        });
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .min_w_0()
            .children(title)
            .children(sections.map(|(index, section)| self.render_section(index, section, cx)))
            .into_any_element()
    }

    fn render_section(
        &self,
        index: usize,
        section: &WikiSection,
        cx: &Context<DatabasePage>,
    ) -> AnyElement {
        let has_title = !section.title.is_empty();
        let is_open = !has_title || self.is_open(index);
        let title = has_title.then(|| {
            section_title(&section.title, is_open, None, None, cx)
                .debug_selector(move || format!("database-wiki-section-{index}"))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_wiki_section(index, cx)))
        });
        let blocks = section.blocks.iter().enumerate().filter(|_| is_open);
        div()
            .id(("database-wiki-section", index))
            .flex()
            .flex_col()
            .gap(px(8.))
            .min_w_0()
            .children(title)
            .children(blocks.map(|(index, block)| render_block(index, block, cx)))
            .into_any_element()
    }
}

fn render_block(index: usize, block: &WikiBlock, cx: &Context<DatabasePage>) -> AnyElement {
    let line = || div().max_w(px(TEXT_WIDTH_PX)).min_w_0();
    match block {
        WikiBlock::Heading(title) => line()
            .pt(px(4.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.clone())
            .into_any_element(),
        WikiBlock::Text(text) => line()
            .child(render_text(("wiki-text", index), text, cx))
            .into_any_element(),
        WikiBlock::Item { depth, text } => {
            let depth = u16::try_from(*depth).unwrap_or(u16::MAX);
            line()
                .flex()
                .gap(px(8.))
                .pl(px(INDENT_PX * f32::from(depth)))
                .child(muted("•", cx).flex_none())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(render_text(("wiki-text", index), text, cx)),
                )
                .into_any_element()
        }
        WikiBlock::Table {
            columns,
            rows,
            more_rows,
        } => render_table(index, (columns, rows), *more_rows, cx),
    }
}

/// `text` with its links in another color. A click opens the entry or the page of a link.
fn render_text(
    id: (&'static str, usize),
    text: &WikiText,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let shown = SharedString::from(text.text.clone());
    if text.links.is_empty() {
        return shown.into_any_element();
    }
    let style = HighlightStyle {
        color: Some(Theme::get(cx).colors.accent),
        ..HighlightStyle::default()
    };
    let ranges: Vec<_> = text.links.iter().map(|link| link.range.clone()).collect();
    let styled = ranges.iter().map(|range| (range.clone(), style));
    let styled = StyledText::new(shown).with_highlights(styled.collect::<Vec<_>>());
    let pages: Vec<_> = text.links.iter().map(|link| link.page.clone()).collect();
    let this = cx.weak_entity();
    InteractiveText::new(id, styled)
        .on_click(ranges, move |index, window, cx| {
            let _ = this.update(cx, |this, cx| {
                this.open_wiki_link(&pages[index], window, cx);
            });
        })
        .into_any_element()
}

fn render_table(
    index: usize,
    (columns, rows): (&[WikiText], &[Vec<WikiText>]),
    more_rows: usize,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let count = rows.iter().map(Vec::len).max().unwrap_or_default();
    // A column with a longer text gets more of the width.
    let share = |column: usize| {
        let rows = rows.iter().map(Vec::as_slice).chain([columns]);
        let lengths = rows.filter_map(|row| row.get(column));
        let longest = lengths.map(|cell| cell.text.chars().count()).max();
        f32::from(u16::try_from(longest.unwrap_or(0).clamp(12, 60)).unwrap_or(60))
    };
    let shares: Vec<f32> = (0..count).map(share).collect();
    let row = |number: usize, cells: &[WikiText]| -> Div {
        let cells = shares.iter().enumerate().map(|(column, share)| {
            let id = ("wiki-cell", (index * 100 + number) * 100 + column);
            let mut cell = div()
                .min_w_0()
                .children(cells.get(column).map(|cell| render_text(id, cell, cx)));
            cell.style().flex_grow = Some(*share);
            cell.style().flex_basis = Some(relative(0.).into());
            cell
        });
        div()
            .flex()
            .gap(px(COLUMN_GAP_PX))
            .px(px(8.))
            .py(px(4.))
            .children(cells)
    };
    let header = (!columns.is_empty()).then(|| {
        row(0, columns)
            .text_color(theme.colors.text_muted)
            .border_b_1()
            .border_color(theme.colors.hairline)
    });
    let lines = rows.iter().enumerate().map(|(number, cells)| {
        row(number + 1, cells).when(number % 2 == 1, |row| row.bg(theme.colors.raised))
    });
    let more =
        (more_rows > 0).then(|| muted(format!("{more_rows} more on the wiki"), cx).px(px(8.)));
    // A table with many columns scrolls to the side.
    let width = shares.iter().map(|share| share * COLUMN_PX + COLUMN_GAP_PX);
    let table = div()
        .flex()
        .flex_col()
        .min_w(px(width.sum()))
        .children(header)
        .children(lines);
    div()
        .id(("wiki-table", index))
        .min_w_0()
        .overflow_x_scroll()
        .text_size(theme.text.small)
        .child(table)
        .children(more)
        .into_any_element()
}
