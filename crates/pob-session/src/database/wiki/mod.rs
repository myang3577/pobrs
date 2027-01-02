//! Articles of the wikis, which the app loads when the user opens an entry. Only the memory keeps
//! them: the text belongs to the authors of the wiki, so no file of the app has it.

mod article;
mod pages;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use pob_core::Game;
use serde::Deserialize;

pub use self::article::{WikiArticle, WikiBlock, WikiLink, WikiSection, WikiText};
pub use self::pages::{entry_pages, gem_page, page_entry, wiki_url};
use crate::import::TransferError;
use crate::import::transport::{Request, TIME_LIMIT, https_request, read_text};

/// The time without a request after an error of the wiki.
const RETRY_WAIT: Duration = Duration::from_secs(60);

/// The name of the wiki of `game`.
#[must_use]
pub const fn wiki_name(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "PoE Wiki",
        Game::Poe2 => "PoE 2 Wiki",
    }
}

const fn host(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "www.poewiki.net",
        Game::Poe2 => "www.poe2wiki.net",
    }
}

/// The request for the article `page`, as the API of `MediaWiki` defines it.
fn api_url(game: Game, page: &str) -> String {
    let page = utf8_percent_encode(page, NON_ALPHANUMERIC);
    format!(
        "https://{}/w/api.php?action=parse&format=json&formatversion=2&prop=text&redirects=1\
         &disableeditsection=1&disabletoc=1&disablelimitreport=1&page={page}",
        host(game)
    )
}

/// Where the app gets the articles.
pub trait WikiSource: Send + Sync {
    /// Gets the text at `url`.
    ///
    /// # Errors
    ///
    /// Returns an error if the wiki cannot be reached or the answer cannot be read.
    fn get(&self, url: &str) -> Result<String, TransferError>;
}

/// The wikis over HTTPS. A request has only the name of the page.
#[derive(Debug, Clone, Copy, Default)]
pub struct WikiHttps;

impl WikiSource for WikiHttps {
    fn get(&self, url: &str) -> Result<String, TransferError> {
        let answer = https_request(Request::Get(url), TIME_LIMIT)?;
        if answer.status != 200 {
            return Err(TransferError::Status(answer.status));
        }
        read_text(answer.body)
    }
}

/// Why the wiki gave no article.
#[derive(Debug, thiserror::Error)]
pub enum WikiError {
    /// The request failed.
    #[error("couldn't load the article: {0}")]
    Transfer(#[from] TransferError),
    /// The answer is not the JSON that the request expects.
    #[error("couldn't read the answer of the wiki: {0}")]
    Format(#[from] serde_json::Error),
    /// The text of the article is not valid.
    #[error("couldn't read the article: {0}")]
    Markup(#[from] roxmltree::Error),
    /// The wiki refused the request.
    #[error("the wiki refused the request: {0}")]
    Refused(String),
    /// An earlier request failed, and the app does not ask the wiki again yet.
    #[error("the wiki didn't answer an earlier request")]
    Paused,
    /// Nobody waits for the article any more.
    #[error("the article is not needed any more")]
    NotWanted,
}

impl WikiError {
    /// Whether the wiki does not answer, so that a request for another page would fail too.
    const fn is_outage(&self) -> bool {
        matches!(self, Self::Transfer(_) | Self::Refused(_))
    }
}

#[derive(Deserialize)]
struct Answer {
    parse: Option<Page>,
    error: Option<Refusal>,
}

#[derive(Deserialize)]
struct Page {
    title: String,
    text: String,
}

#[derive(Deserialize)]
struct Refusal {
    code: String,
    info: String,
}

/// Gets the articles and keeps them in the memory.
pub struct Wiki {
    source: Arc<dyn WikiSource>,
    /// Held during a request, so that only one runs at a time.
    request: Mutex<()>,
    state: Mutex<State>,
}

/// An article. `None` for a page that the wiki does not have.
type Found = Option<Arc<WikiArticle>>;

#[derive(Default)]
struct State {
    /// The answers by game and page.
    articles: HashMap<(Game, String), Found>,
    /// When the wiki of a game did not answer.
    failed_at: HashMap<Game, Instant>,
}

impl Wiki {
    /// The articles that `source` gets.
    #[must_use]
    pub fn new(source: Arc<dyn WikiSource>) -> Self {
        Self {
            source,
            request: Mutex::default(),
            state: Mutex::default(),
        }
    }

    /// The article of the first of `pages` that the wiki of `game` has. `None` when it has none of
    /// them. The call blocks until the answer comes. It sends no request when `is_wanted` is false
    /// at its turn.
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails now, or if the wiki did not answer in the last minute.
    pub fn article(
        &self,
        game: Game,
        pages: &[String],
        is_wanted: impl Fn() -> bool,
    ) -> Result<Found, WikiError> {
        for page in pages {
            let found = match self.known(game, page) {
                Some(known) => known,
                None => self.request(game, page, &is_wanted)?,
            };
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// Allows a request for an article of `game` right after an error.
    pub fn end_pause(&self, game: Game) {
        self.state().failed_at.remove(&game);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self, game: Game, page: &str) -> Option<Found> {
        self.state().articles.get(&(game, page.to_owned())).cloned()
    }

    fn request(
        &self,
        game: Game,
        page: &str,
        is_wanted: &impl Fn() -> bool,
    ) -> Result<Found, WikiError> {
        let _turn = self.request.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = self.known(game, page) {
            return Ok(known);
        }
        if !is_wanted() {
            return Err(WikiError::NotWanted);
        }
        let failed_at = self.state().failed_at.get(&game).copied();
        if failed_at.is_some_and(|at| at.elapsed() < RETRY_WAIT) {
            return Err(WikiError::Paused);
        }
        let answer = self.load(game, page);
        let mut state = self.state();
        if answer.as_ref().is_err_and(WikiError::is_outage) {
            state.failed_at.insert(game, Instant::now());
        }
        let article = answer?.map(Arc::new);
        let key = (game, page.to_owned());
        state.articles.insert(key, article.clone());
        Ok(article)
    }

    fn load(&self, game: Game, page: &str) -> Result<Option<WikiArticle>, WikiError> {
        let text = self.source.get(&api_url(game, page))?;
        let answer: Answer = serde_json::from_str(&text)?;
        match answer {
            Answer {
                parse: Some(page), ..
            } => Ok(Some(WikiArticle::read(page.title, &page.text)?)),
            Answer {
                error: Some(error), ..
            } if !matches!(error.code.as_str(), "missingtitle" | "invalidtitle") => {
                Err(WikiError::Refused(error.info))
            }
            _ => Ok(None),
        }
    }
}
