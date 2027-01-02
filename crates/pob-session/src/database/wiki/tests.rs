//! Tests of the articles. The texts are our own, in the markup of `MediaWiki`.

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::*;

const ORB: &str = r#"<div class="mw-parser-output"><div class="infobox-page-container">Box</div>
<div class="info-card"><div>Card</div></div>
<p>An <b>orb</b> that changes <a href="/wiki/Magic_item#Top" title="Magic item">magic
items</a> and <span class="hoverbox"><span class="hoverbox&#95;_activator"><img src="a.png" /><a
href="/wiki/Chaos%20Orb">Chaos Orb</a></span><span class="hoverbox&#95;_display">Popup</span></span>.
</p><h2><span class="mw-headline">Use</span></h2><h3>Crafting</h3>
<ul><li>First <span class="mwe-math-element">\frac{1}{2}</span><ul><li>Inner <a href="/wiki/File:A.png">file</a></li></ul></li></ul>
<table><caption></caption><tbody><tr><th>Item</th><th><img alt="Cost" src="b.png" /></th><th>Note</th></tr>
<tr><td rowspan="2">Ring</td><td>1</td><td>a<br />b</td></tr>
<tr><td colspan="2">2</td></tr></tbody></table>
<h2>References</h2><ol class="references"><li>Source</li></ol><h2>Empty</h2></div>"#;

fn plain(text: &str) -> WikiText {
    WikiText {
        text: text.to_owned(),
        links: Vec::new(),
    }
}

#[test]
fn an_article_keeps_its_text_and_loses_its_layout() -> Result<(), Box<dyn std::error::Error>> {
    let article = WikiArticle::read("Orb".to_owned(), ORB)?;
    let [intro, usage] = article.sections.as_slice() else {
        return Err(format!("{:?}", article.sections).into());
    };
    let [WikiBlock::Text(text)] = intro.blocks.as_slice() else {
        return Err(format!("{intro:?}").into());
    };
    assert_eq!(text.text, "An orb that changes magic items and Chaos Orb.");
    let links = text.links.iter();
    let links: Vec<_> = links
        .map(|link| (&text.text[link.range.clone()], link.page.as_str()))
        .collect();
    assert_eq!(
        links,
        [("magic items", "Magic item"), ("Chaos Orb", "Chaos Orb")]
    );
    assert_eq!(usage.title, "Use");
    assert_eq!(
        usage.blocks,
        [
            WikiBlock::Heading("Crafting".to_owned()),
            WikiBlock::Item {
                depth: 0,
                text: plain("First (formula on the wiki)"),
            },
            WikiBlock::Item {
                depth: 1,
                text: plain("Inner file"),
            },
            WikiBlock::Table {
                columns: ["Item", "Cost", "Note"].map(plain).to_vec(),
                rows: vec![
                    ["Ring", "1", "a\nb"].map(plain).to_vec(),
                    ["", "2", ""].map(plain).to_vec(),
                ],
                more_rows: 0,
            },
        ]
    );
    Ok(())
}

#[test]
fn a_long_table_says_how_many_rows_are_missing() -> Result<(), Box<dyn std::error::Error>> {
    let html = format!("<table>{}</table>", "<tr><td>row</td></tr>".repeat(60));
    let article = WikiArticle::read("Long".to_owned(), &html)?;
    let blocks = &article.sections[0].blocks;
    assert!(
        matches!(&blocks[..], [WikiBlock::Table { rows, more_rows: 10, .. }] if rows.len() == 50),
        "{blocks:?}"
    );
    Ok(())
}

/// A wiki with one page, which counts its requests.
#[derive(Default)]
struct OnePage {
    requests: AtomicUsize,
}

impl WikiSource for OnePage {
    fn get(&self, url: &str) -> Result<String, TransferError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        if url.ends_with("page=Chaos%20Orb") {
            return Ok(json!({"parse": {"title": "Chaos Orb", "text": "<p>Text</p>"}}).to_string());
        }
        if url.ends_with("page=Broken") {
            return Err(TransferError::Status(503));
        }
        let error = json!({"code": "missingtitle", "info": "The page does not exist."});
        Ok(json!({ "error": error }).to_string())
    }
}

#[test]
fn a_page_loads_once_and_an_error_stops_the_next_requests() -> Result<(), WikiError> {
    let source = Arc::new(OnePage::default());
    let wiki = Wiki::new(source.clone());
    for _ in 0..2 {
        let article = wiki.article(Game::Poe1, "Chaos Orb")?;
        assert_eq!(
            article.map(|found| found.title.clone()).as_deref(),
            Some("Chaos Orb")
        );
        assert_eq!(wiki.article(Game::Poe1, "No page")?, None);
    }
    assert_eq!(source.requests.load(Ordering::SeqCst), 2);
    let broken = wiki.article(Game::Poe1, "Broken");
    assert!(matches!(broken, Err(WikiError::Transfer(_))), "{broken:?}");
    let paused = wiki.article(Game::Poe2, "Chaos Orb");
    assert!(matches!(paused, Err(WikiError::Paused)), "{paused:?}");
    assert!(
        wiki.article(Game::Poe1, "Chaos Orb")?.is_some(),
        "a known page needs no request"
    );
    assert_eq!(source.requests.load(Ordering::SeqCst), 3);
    Ok(())
}

#[test]
fn the_address_of_a_page_has_its_name() {
    assert_eq!(
        wiki_url(Game::Poe2, "Chaos Orb"),
        "https://www.poe2wiki.net/wiki/Chaos_Orb"
    );
    assert!(api_url(Game::Poe1, "Xoph's Blood").ends_with("&page=Xoph%27s%20Blood"));
}
