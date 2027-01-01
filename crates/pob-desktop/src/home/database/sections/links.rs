//! The links to other entries, with the picture and the color of each entry.

use std::sync::Arc;

use gpui::{AnyElement, Context, Div, IntoElement, Stateful, div, prelude::*, px};
use pob_session::database::{DetailSection, EntryId, EntryLink, SectionBody};
use rubigo::Theme;
use rustc_hash::FxHashMap;

use crate::assets::row_icon::Picture;
use crate::home::database::DatabasePage;
use crate::home::database::catalog::Row;
use crate::home::database::details::MAX_OPEN_LINKS;
use crate::home::database::render::{on_button, tile};

const ICON_PX: f32 = 20.;

/// The rows of the entries that the sections of an entry link to.
pub(in crate::home::database) type LinkedRows = FxHashMap<EntryId, Arc<Row>>;

/// The links of `section` to other entries.
fn links(section: &DetailSection) -> Vec<&EntryLink> {
    match &section.body {
        SectionBody::Links(links) => links.iter().collect(),
        SectionBody::Quality { additional, .. } => {
            let additional = additional.iter();
            additional.map(|additional| &additional.passive).collect()
        }
        SectionBody::Effects { groups, .. } => {
            let effects = groups.iter().flat_map(|group| &group.rows);
            effects.map(|effect| &effect.entry).collect()
        }
        SectionBody::Affixes { passives, .. } => {
            passives.values().map(|passive| &passive.entry).collect()
        }
        SectionBody::Lines(_)
        | SectionBody::Table(_)
        | SectionBody::GemLevels(_)
        | SectionBody::Foulborn(_)
        | SectionBody::Conquered(_)
        | SectionBody::Modifiers { .. } => Vec::new(),
    }
}

impl DatabasePage {
    /// The rows of the entries that `sections` link to.
    pub(in crate::home::database) fn linked_rows(&self, sections: &[DetailSection]) -> LinkedRows {
        sections
            .iter()
            .flat_map(links)
            .filter_map(|link| Some((link.id.clone(), self.row(&link.id)?)))
            .collect()
    }
}

/// The button `button` that opens the entry of `link`, whose row is `row`.
fn link_tile(
    button: String,
    link: &EntryLink,
    row: Option<&Row>,
    has_picture: bool,
    cx: &Context<DatabasePage>,
) -> Stateful<Div> {
    let theme = Theme::get(cx);
    let color = row.and_then(|row| row.color).map(on_button);
    let icon = row
        .map(|row| &row.icon)
        .filter(|icon| has_picture && icon.is_of_entry());
    let id = link.id.clone();
    tile(button, link.name.clone(), theme)
        .flex()
        .items_center()
        .gap(px(6.))
        .px(theme.space.md)
        .py(theme.space.xs)
        .children(icon.cloned().map(|icon| Picture {
            icon,
            size: ICON_PX,
        }))
        .child(
            div()
                .text_color(color.unwrap_or(theme.colors.text))
                .child(link.name.clone()),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.open_entry(id.clone(), window, cx);
        }))
}

/// The button `button` that opens the entry of `link`, whose row is in `rows`.
pub(in crate::home::database) fn entry_link(
    button: &str,
    link: &EntryLink,
    rows: &LinkedRows,
    cx: &Context<DatabasePage>,
) -> Stateful<Div> {
    let row = rows.get(&link.id).map(|row| &**row);
    link_tile(button.to_owned(), link, row, true, cx)
}

/// The links of a section.
pub(super) fn render_links(
    links: &[EntryLink],
    rows: &LinkedRows,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    // The cache of the item art does not have room for all pictures of a very long list.
    let has_pictures = links.len() <= MAX_OPEN_LINKS;
    let links = links.iter().enumerate().map(|(index, link)| {
        let row = rows.get(&link.id).map(|row| &**row);
        let button = format!("database-link-{index}");
        link_tile(button, link, row, has_pictures, cx)
    });
    div()
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(links)
        .into_any_element()
}
