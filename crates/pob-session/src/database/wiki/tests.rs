//! Tests of the articles. The texts are our own, in the markup of `MediaWiki`.

use pob_data_gen::reference::ReferenceCategory;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use super::*;
use crate::database::{DatabaseCategory, DatabaseEntry, EntryArt, EntryFilter};

const ORB: &str = r#"<div class="mw-parser-output"><div class="infobox-page-container">Box</div>
<div class="info-card"><div>Card</div></div>
<p>An <b>orb</b> that changes <a href="/wiki/Magic_item#Top" title="Magic item">magic
items</a> and <span class="hoverbox"><span class="hoverbox&#95;_activator"><img src="a.png" /><a
href="/wiki/Chaos%20Orb">Chaos Orb</a></span><span class="hoverbox&#95;_display">Popup</span></span>.
</p><h2><span class="mw-headline">Use</span></h2><h3>Crafting</h3>
<ul><li>First <span class="mwe-math-element">\frac{1}{2}</span><ul><li>Inner <a href="/wiki/File:A.png">file</a>
<a class="new" href="/wiki/Gone/edit?redlink=1">gone</a></li></ul></li></ul>
<table><caption></caption><tbody><tr><th>Item</th><th><img alt="Cost" src="b.png" /></th><th>Note</th></tr>
<tr><td rowspan="2">Ring</td><td>1</td><td><span class="group">a</span><span class="group">b</span><hr />c</td></tr>
<tr><td>2</td><td><img alt="" src="c.png" /><img alt="" src="d.png" /></td></tr></tbody></table>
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
                text: plain("Inner file gone"),
            },
            WikiBlock::Table {
                columns: ["Item", "Cost", "Note"].map(plain).to_vec(),
                rows: vec![
                    ["Ring", "1", "a\nb\nc"].map(plain).to_vec(),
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

fn title(wiki: &Wiki, game: Game, pages: &[&str]) -> Result<Option<String>, WikiError> {
    let pages: Vec<_> = pages.iter().map(|&page| page.to_owned()).collect();
    let article = wiki.article(game, &pages, || true)?;
    Ok(article.map(|article| article.title.clone()))
}

#[test]
fn a_page_loads_once_and_an_outage_stops_the_next_requests() -> Result<(), WikiError> {
    let source = Arc::new(OnePage::default());
    let wiki = Wiki::new(source.clone());
    let orb = Some("Chaos Orb".to_owned());
    for _ in 0..2 {
        assert_eq!(title(&wiki, Game::Poe1, &["No page", "Chaos Orb"])?, orb);
    }
    assert_eq!(source.requests.load(Ordering::SeqCst), 2);
    let broken = title(&wiki, Game::Poe1, &["Broken"]);
    assert!(matches!(broken, Err(WikiError::Transfer(_))), "{broken:?}");
    let paused = title(&wiki, Game::Poe1, &["Another"]);
    assert!(matches!(paused, Err(WikiError::Paused)), "{paused:?}");
    assert_eq!(source.requests.load(Ordering::SeqCst), 3);
    // A known page needs no request, and the wiki of the other game has its own pause.
    assert_eq!(title(&wiki, Game::Poe1, &["Chaos Orb"])?, orb);
    assert_eq!(title(&wiki, Game::Poe2, &["Chaos Orb"])?, orb);
    wiki.end_pause(Game::Poe1);
    assert_eq!(title(&wiki, Game::Poe1, &["Another"])?, None);
    Ok(())
}

#[test]
fn an_article_that_nobody_waits_for_sends_no_request() {
    let source = Arc::new(OnePage::default());
    let wiki = Wiki::new(source.clone());
    let answer = wiki.article(Game::Poe1, &["Chaos Orb".to_owned()], || false);
    assert!(matches!(answer, Err(WikiError::NotWanted)), "{answer:?}");
    assert_eq!(source.requests.load(Ordering::SeqCst), 0);
}

#[test]
fn the_address_of_a_page_has_its_name() {
    let url = |game, name| wiki_url(game, name);
    assert_eq!(
        url(Game::Poe1, "Doryani's Prototype"),
        "https://www.poewiki.net/wiki/Doryani's_Prototype"
    );
    assert_eq!(
        url(Game::Poe2, "Chance can Surpass 100%"),
        "https://www.poe2wiki.net/wiki/Chance_can_Surpass_100%25"
    );
    assert!(api_url(Game::Poe1, "Xoph's Blood").ends_with("&page=Xoph%27s%20Blood"));
}

fn entry(name: &str, kind: &str) -> DatabaseEntry {
    DatabaseEntry {
        key: format!("{kind} {name}"),
        name: name.to_owned(),
        detail: String::new(),
        group: None,
        level: None,
        filters: vec![EntryFilter::Kind(kind.to_owned())],
        lines: Vec::new(),
        legacy_lines: Vec::new(),
        art: EntryArt::None,
    }
}

#[test]
fn an_entry_asks_for_the_page_of_its_item() {
    let pages = |game, category, name, kind| entry_pages(game, category, &entry(name, kind));
    let (gems, bases) = (DatabaseCategory::Gems, DatabaseCategory::Bases);
    assert_eq!(
        pages(Game::Poe1, gems, "Maim", "Support gem"),
        ["Maim Support"]
    );
    assert_eq!(
        pages(Game::Poe2, gems, "Maim", "Support gem"),
        ["Maim (support gem)", "Maim"]
    );
    assert_eq!(
        pages(Game::Poe1, gems, "Fireball", "Skill gem"),
        ["Fireball"]
    );
    assert_eq!(
        pages(Game::Poe1, bases, "Two-Stone Ring (Cold/Lightning)", "Ring"),
        ["Two-Stone Ring"]
    );
    let modifiers = pages(Game::Poe1, DatabaseCategory::Modifiers, "Ring", "Ring");
    assert_eq!(modifiers, Vec::<String>::new());
}

#[test]
fn a_link_opens_the_entry_that_its_page_is_about() {
    let entries = [
        (DatabaseCategory::Gems, entry("Blind", "Support gem")),
        (DatabaseCategory::Tattoos, entry("Acrobatics", "Tattoo")),
        (DatabaseCategory::Passives, entry("Acrobatics", "Keystone")),
        (DatabaseCategory::Passives, entry("Armour", "Small passive")),
        (DatabaseCategory::Passives, entry("Blind", "Notable")),
        (DatabaseCategory::Keywords, entry("Blind", "")),
        (
            DatabaseCategory::Reference(ReferenceCategory::Quests),
            entry("The Maven", "Endgame"),
        ),
        (DatabaseCategory::Monsters, entry("The Maven", "Eldritch")),
    ];
    let opens = |page| {
        let entries = entries.iter().map(|(category, entry)| (*category, entry));
        page_entry(Game::Poe1, page, entries).map(|id| (id.category, id.key))
    };
    let id = |category, key: &str| Some((category, key.to_owned()));
    assert_eq!(opens("Blind"), id(DatabaseCategory::Keywords, " Blind"));
    assert_eq!(
        opens("Blind Support"),
        id(DatabaseCategory::Gems, "Support gem Blind")
    );
    assert_eq!(
        opens("Acrobatics"),
        id(DatabaseCategory::Passives, "Keystone Acrobatics")
    );
    assert_eq!(opens("Armour"), None);
    assert_eq!(
        opens("The Maven"),
        id(DatabaseCategory::Monsters, "Eldritch The Maven")
    );
}
