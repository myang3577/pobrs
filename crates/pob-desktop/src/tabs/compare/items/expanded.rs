//! The expanded mode of the Items view (upstream `DrawItemExpanded`): both items of a slot in
//! full, with marks on the modifier lines that differ.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px,
};
use pob_workbench::BuildView;
use pob_workbench::views::compare::items::{
    ItemDetails, ItemRow, ItemSide, MISSING_NODE_TEXT, ModMark, SlotDiff, item_details, mod_mark,
    mod_marks,
};
use rubigo::Theme;

use super::{CompareItems, added_color, columns, diff_color, place_key, removed_color};
use crate::widgets::colors;
use crate::widgets::item_card::item_name_color;

/// The details of `side`, an item of `build`.
fn details_of(build: &BuildView, side: Option<&ItemSide>) -> Option<ItemDetails> {
    side.map(|side| item_details(build, side))
}

/// The modifier lines of an item by template, to mark the lines of the other item.
fn marks_of(details: Option<&ItemDetails>) -> BTreeMap<String, String> {
    let lines: Vec<String> = details.map_or_else(Vec::new, |details| details.mod_sections.concat());
    mod_marks(&lines)
}

/// One modifier line with its mark.
fn mod_line(line: &str, other: &BTreeMap<String, String>) -> Div {
    let mark = mod_mark(line, other);
    let row = div().child(format!("{}{line}", mark.prefix()));
    match mark {
        ModMark::Added | ModMark::Higher => row.text_color(added_color()),
        ModMark::Lower => row.text_color(colors::danger()),
        ModMark::None => row,
    }
}

/// The name, values, and marked modifier lines of one item. Each modifier section is a list of its
/// own, as upstream leaves a gap between the sections. `copies` sit over the top right.
fn expanded_item(
    side: Option<&ItemSide>,
    details: Option<&ItemDetails>,
    other: &BTreeMap<String, String>,
    copies: Option<Div>,
    selector: String,
    cx: &Context<CompareItems>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let (Some(side), Some(details)) = (side, details) else {
        return div()
            .my(px(14.))
            .text_color(theme.colors.text_muted)
            .child("(empty)")
            .into_any_element();
    };
    let sections = details.mod_sections.iter().enumerate().map(|(at, lines)| {
        div()
            .when(at > 0, |section| section.mt(px(4.8)))
            .children(lines.iter().map(|line| mod_line(line, other)))
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .children(copies.map(|copies| div().absolute().top_0().right_0().child(copies)))
        .child(
            div()
                .text_color(item_name_color(&side.raw))
                .child(side.title.clone()),
        )
        .children(details.properties.iter().map(|line| {
            div()
                .text_color(theme.colors.text_muted)
                .child(line.clone())
        }))
        .child(
            div()
                .flex()
                .flex_col()
                .debug_selector(move || selector.clone())
                .children(sections),
        )
        .children(
            details
                .flags
                .iter()
                .map(|flag| div().text_color(removed_color()).child(flag.clone())),
        )
        .into_any_element()
}

impl CompareItems {
    /// One slot of the expanded mode: the slot and its mark, then both items in full.
    pub(super) fn render_block(
        row: &ItemRow,
        (primary, compared): (&BuildView, &BuildView),
        cx: &Context<Self>,
    ) -> AnyElement {
        let diff = SlotDiff::of(row);
        let own = details_of(primary, row.primary.as_ref());
        let other = details_of(compared, row.compared.as_ref());
        let key = place_key(&row.place);
        let unallocated = row.primary.as_ref().is_some_and(|side| side.unallocated);
        let heading = div()
            .my(px(18.6))
            .flex()
            .font_weight(FontWeight::BOLD)
            .child(format!("{}:", row.label))
            .when_some(unallocated.then_some(()), |heading, ()| {
                heading.child(div().text_color(colors::warn()).child(MISSING_NODE_TEXT))
            })
            .child(" ")
            .child(div().text_color(diff_color(diff, cx)).child(diff.text()));
        div()
            .flex()
            .flex_col()
            .child(heading)
            .child(
                columns()
                    .child(expanded_item(
                        row.primary.as_ref(),
                        own.as_ref(),
                        &marks_of(other.as_ref()),
                        None,
                        format!("compare-mods-{key}-primary"),
                        cx,
                    ))
                    .child(expanded_item(
                        row.compared.as_ref(),
                        other.as_ref(),
                        &marks_of(own.as_ref()),
                        Self::render_copies(row, cx),
                        format!("compare-mods-{key}-compared"),
                        cx,
                    )),
            )
            .into_any_element()
    }
}
