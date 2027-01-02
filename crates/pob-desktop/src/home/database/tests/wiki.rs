//! The article of the wiki below an entry.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use pob_session::database::wiki::{Wiki, WikiSource};
use pob_session::import::TransferError;

use super::*;
use crate::home::database::sections::wiki::{OPEN_TIME, WikiArticles};

/// A wiki with the page of each keyword, which counts its requests.
#[derive(Default)]
struct KeywordPages {
    requests: AtomicUsize,
    is_down: AtomicBool,
}

impl WikiSource for KeywordPages {
    fn get(&self, _: &str) -> Result<String, TransferError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        if self.is_down.load(Ordering::SeqCst) {
            return Err(TransferError::Timeout);
        }
        let text = "<p>About it</p><h2>Mechanics</h2><p>More</p>\
            <h2>Version history</h2><p>Old</p>";
        Ok(json!({"parse": {"title": "Page", "text": text}}).to_string())
    }
}

#[gpui::test]
fn an_article_loads_below_the_entry_that_stays_open(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_wiki", cx) else {
        return;
    };
    let pages = Arc::new(KeywordPages::default());
    let wiki = Arc::new(Wiki::new(pages.clone()));
    test.cx.update(|_, cx| WikiArticles::install(wiki, cx));
    click(test.cx, "database-category-Keywords");
    let shows =
        |cx: &mut VisualTestContext, selector: &'static str| cx.debug_bounds(selector).is_some();
    assert!(shows(test.cx, "database-wiki"), "the section waits");
    // The arrow keys go past an entry without a request.
    test.cx.simulate_keystrokes("down");
    settle(test.cx);
    assert_eq!(pages.requests.load(Ordering::SeqCst), 0);
    test.cx.executor().advance_clock(OPEN_TIME);
    settle(test.cx);
    assert_eq!(pages.requests.load(Ordering::SeqCst), 1);
    assert!(shows(test.cx, "database-wiki-section-2"));
    let open = |test: &PageTest<'_>| {
        test.page.read_with(test.cx, |page, _| {
            let wiki = page.entry()?.wiki.as_ref()?;
            Some([0, 1, 2].map(|section| wiki.is_open(section)))
        })
    };
    assert_eq!(open(&test), Some([true, true, false]));
    click(test.cx, "database-wiki-section-2");
    assert_eq!(open(&test), Some([true, true, true]));
}

#[gpui::test]
fn an_article_that_did_not_load_can_load_again(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_wiki_retry", cx) else {
        return;
    };
    let pages = Arc::new(KeywordPages::default());
    pages.is_down.store(true, Ordering::SeqCst);
    let wiki = Arc::new(Wiki::new(pages.clone()));
    test.cx.update(|_, cx| WikiArticles::install(wiki, cx));
    click(test.cx, "database-category-Keywords");
    test.cx.executor().advance_clock(OPEN_TIME);
    settle(test.cx);
    assert!(test.cx.debug_bounds("database-wiki-section-2").is_none());
    pages.is_down.store(false, Ordering::SeqCst);
    click(test.cx, "database-wiki-retry");
    settle(test.cx);
    assert!(test.cx.debug_bounds("database-wiki-section-2").is_some());
}
