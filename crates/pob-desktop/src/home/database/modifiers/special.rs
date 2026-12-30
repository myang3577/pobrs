//! The modifiers that are not in the affix pools: enchantments, Crucible modifiers, and Synthesis
//! implicits. A long section has its own search.

use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, Hsla, Subscription, Window, div, prelude::*, px,
    rgb,
};
use pob_format::localize_number;
use pob_format::search::SearchQuery;
use pob_session::database::{DetailSection, ModifierList, ModifierRow, ModifierTier, SectionBody};
use rubigo::{TextInput, TextInputEvent, Theme};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{AFFIXES_MIN_PX, MODIFIER_COLOR, disclosure};
use crate::home::database::details::EntryView;
use crate::home::database::{DatabasePage, SEARCH_LIMIT};
use crate::widgets::form::muted;

/// A section with fewer modifiers has no search.
const SEARCH_MIN_ROWS: usize = 50;
const SEARCH_WIDTH_PX: f32 = 300.;
/// The width of the name of a tier, such as `Level 56`.
const TIER_PX: f32 = 64.;
/// The width of the name of a labyrinth.
const LABYRINTH_PX: f32 = 140.;
/// The space that a chevron takes before a label.
const CHEVRON_PX: f32 = 22.;

/// The search of a section.
struct SectionSearch {
    input: Entity<TextInput>,
    /// The positions of the modifiers that match. `None` shows all.
    found: Option<FxHashSet<usize>>,
    _subscription: Subscription,
}

/// The searches of the long sections of an entry, by the position of the section.
#[derive(Default)]
pub(in crate::home::database) struct SectionSearches(FxHashMap<usize, SectionSearch>);

/// The modifier lists of `section`.
fn lists(section: &DetailSection) -> &[ModifierList] {
    match &section.body {
        SectionBody::Modifiers { lists, .. } => lists,
        _ => &[],
    }
}

/// The positions of the modifiers of `lists` that `text` finds. `None` without a search.
fn find(lists: &[ModifierList], text: &str) -> Option<FxHashSet<usize>> {
    let query = SearchQuery::parse(text);
    if query.is_empty() {
        return None;
    }
    let matches = |row: &ModifierRow| {
        let tiers = row.tiers.iter().flat_map(|tier| &tier.lines);
        let lines: Vec<&String> = std::iter::once(&row.label).chain(tiers).collect();
        query.matches_text(&lines)
    };
    let rows = lists.iter().flat_map(|list| &list.rows).enumerate();
    let found = rows.filter(|(_, row)| matches(row));
    Some(found.map(|(position, _)| position).collect())
}

impl SectionSearches {
    /// The searches of the long sections of `sections`.
    pub(in crate::home::database) fn new(
        sections: &[DetailSection],
        window: &mut Window,
        cx: &mut Context<DatabasePage>,
    ) -> Self {
        let mut searches = FxHashMap::default();
        for (index, section) in sections.iter().enumerate() {
            let count: usize = lists(section).iter().map(|list| list.rows.len()).sum();
            if count < SEARCH_MIN_ROWS {
                continue;
            }
            let label = format!("Search {}", section.title);
            let input = cx.new(|cx| {
                TextInput::search(window, cx)
                    .max_chars(SEARCH_LIMIT)
                    .placeholder("Search these modifiers")
                    .aria_label(label)
            });
            let follow = move |page: &mut DatabasePage,
                               input: Entity<TextInput>,
                               event: &TextInputEvent,
                               cx: &mut Context<DatabasePage>| {
                if matches!(event, TextInputEvent::Change) {
                    let text = input.read(cx).text().to_string();
                    page.search_section(index, &text, cx);
                }
            };
            let search = SectionSearch {
                found: None,
                _subscription: cx.subscribe(&input, follow),
                input,
            };
            searches.insert(index, search);
        }
        Self(searches)
    }
}

impl DatabasePage {
    /// Shows only the modifiers of the section `index` that `text` finds.
    fn search_section(&mut self, index: usize, text: &str, cx: &mut Context<Self>) {
        if let Some(view) = self.entry_mut()
            && let Some(section) = view.sections.get(index)
            && let Some(search) = view.searches.0.get_mut(&index)
        {
            search.found = find(lists(section), text);
            cx.notify();
        }
    }
}

/// The modifiers of the section `index`, a list for each origin.
pub(in crate::home::database) fn render_modifiers(
    view: &EntryView,
    index: usize,
    section: &DetailSection,
    cx: &Context<DatabasePage>,
) -> AnyElement {
    let SectionBody::Modifiers { note, lists, .. } = &section.body else {
        return div().into_any_element();
    };
    let search = view.searches.0.get(&index);
    let found = search.and_then(|search| search.found.as_ref());
    let is_shown = |position: &usize| found.is_none_or(|found| found.contains(position));
    let mut first = 0;
    let shown = lists.iter().filter_map(|list| {
        let positions = first..first + list.rows.len();
        first = positions.end;
        let rows = positions.zip(&list.rows);
        let rows: Vec<_> = rows.filter(|(position, _)| is_shown(position)).collect();
        (!rows.is_empty()).then(|| render_list(view, index, list, &rows, cx))
    });
    let shown: Vec<Div> = shown.collect();
    let is_empty = shown.is_empty();
    let search = search.map(|search| {
        div()
            .debug_selector(move || format!("database-section-search-{index}"))
            .w(px(SEARCH_WIDTH_PX))
            .child(search.input.clone())
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(8.))
        .children(note.as_ref().map(|note| muted(note.clone(), cx)))
        .children(search)
        .when(is_empty, |body| {
            body.child(muted("Nothing matches your search.", cx))
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(px(16.))
                .children(shown),
        )
        .into_any_element()
}

/// The modifiers `rows` of `list`, each with its position in the section.
fn render_list(
    view: &EntryView,
    section: usize,
    list: &ModifierList,
    rows: &[(usize, &ModifierRow)],
    cx: &Context<DatabasePage>,
) -> Div {
    let theme = Theme::get(cx);
    let count = localize_number(&rows.len().to_string());
    let title = list.title.as_ref().map(|title| {
        div()
            .flex()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.colors.hairline)
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.clone())
            .child(muted(count, cx))
    });
    // The labels align when only some of the modifiers have tiers.
    let has_tiers = list.rows.iter().any(|row| !row.tiers.is_empty());
    let rows = rows.iter().map(|&(position, row)| {
        let id = (section, position);
        let line = if row.tiers.is_empty() {
            render_plain(id, row, has_tiers)
        } else {
            render_tiered(view, id, row, cx)
        };
        line.border_b_1().border_color(theme.colors.hairline)
    });
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w(px(AFFIXES_MIN_PX))
        .children(title)
        .children(rows)
}

/// A modifier without tiers.
fn render_plain((section, position): (usize, usize), row: &ModifierRow, is_indented: bool) -> Div {
    div()
        .debug_selector(move || format!("database-modifier-{section}-{position}"))
        .px(px(8.))
        .py(px(5.))
        .when(is_indented, |line| line.pl(px(8. + CHEVRON_PX)))
        .text_color(rgb(MODIFIER_COLOR))
        .child(row.label.clone())
}

/// A modifier that shows its tiers after a click.
fn render_tiered(
    view: &EntryView,
    id: (usize, usize),
    row: &ModifierRow,
    cx: &Context<DatabasePage>,
) -> Div {
    let theme = Theme::get(cx);
    let is_open = view.open_affixes.contains(&id);
    let line_color: Hsla = rgb(MODIFIER_COLOR).into();
    let (label_color, name_width) = if row.is_skill {
        (theme.colors.text, LABYRINTH_PX)
    } else {
        (line_color, TIER_PX)
    };
    let title = disclosure(id, row.label.clone(), is_open, cx)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(label_color)
                .child(row.label.clone()),
        )
        .child(
            muted(row.detail.clone(), cx)
                .flex_none()
                .text_size(theme.text.small),
        );
    let tier = |tier: &ModifierTier| {
        div()
            .flex()
            .gap(px(8.))
            .py(px(3.))
            .child(muted(tier.name.clone(), cx).flex_none().w(px(name_width)))
            .child(div().flex_1().min_w_0().children(tier.lines.clone()))
    };
    div().child(title).when(is_open, |body| {
        body.child(
            div()
                .pl(px(8. + CHEVRON_PX))
                .pb(px(8.))
                .text_size(theme.text.small)
                .children(row.tiers.iter().map(tier)),
        )
    })
}
