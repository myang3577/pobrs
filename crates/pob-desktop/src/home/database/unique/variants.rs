//! The variant and the version of the item that shows, or the enchantment of a cluster jewel.

use gpui::{AnyElement, App, Context, div, prelude::*, px};
use pob_build::VariantSlot;
use pob_session::database::{DetailSection, EntryCard, VariantChoice};
use rubigo::Theme;

use crate::home::database::DatabasePage;
use crate::home::database::details::{DetailsState, EntryView, LoadedEntry, open_at_first};
use crate::home::database::sections::quality::closed_groups;
use crate::tabs::items::controls::variants::VariantOwner;
use crate::widgets::item_card::MAX_WIDTH;

/// The names of the drop-downs of `slots`. Several variants have numbers.
fn slot_labels(slots: &[VariantSlot]) -> Vec<String> {
    let is_variant =
        |slot: &VariantSlot| matches!(slot, VariantSlot::Primary | VariantSlot::Alt(_));
    let has_numbers = slots.iter().filter(|slot| is_variant(slot)).count() > 1;
    let mut number = 0;
    let labels = slots.iter().map(|slot| match slot {
        VariantSlot::Version => "Version".to_owned(),
        VariantSlot::Base => "Base".to_owned(),
        VariantSlot::Primary | VariantSlot::Alt(_) if has_numbers => {
            number += 1;
            format!("Variant {number}")
        }
        VariantSlot::Primary | VariantSlot::Alt(_) => "Variant".to_owned(),
    });
    labels.collect()
}

/// The least width of the names of the drop-downs, so that the drop-downs of an item align.
const LABEL_PX: f32 = 72.;
/// The width of the longest name, "Enchantment".
const LONGEST_LABEL_PX: f32 = 96.;
/// The space between a name and its drop-down.
const LABEL_GAP_PX: f32 = 8.;

static OWNER: VariantOwner<DatabasePage> = VariantOwner {
    controls: |page| page.entry().map(|view| &view.variants),
    choose: DatabasePage::choose_variant,
    max_width: MAX_WIDTH - LONGEST_LABEL_PX - LABEL_GAP_PX,
};

impl EntryView {
    /// The item text holds all the selections, including the other slots of a jewel.
    pub(in crate::home::database) fn chosen_variant(&self) -> Option<VariantChoice> {
        let EntryCard::Item(item) = &self.card else {
            return None;
        };
        if !item.is_unique {
            return None;
        }
        let selector = item
            .variants
            .iter()
            .find(|selector| selector.selected.is_some())?;
        Some(VariantChoice::Selected {
            raw: item.raw.clone(),
            slot: selector.slot,
            variant: selector.selected?,
        })
    }

    /// Puts the variants of the item in the drop-downs.
    pub(in crate::home::database) fn sync_variants(&mut self, cx: &mut Context<DatabasePage>) {
        if let EntryCard::Item(item) = &self.card {
            self.variants.sync(item.variants.clone(), false, &OWNER, cx);
        }
    }

    /// The drop-downs above `card`, as wide as the card, and `below` under it. All are in one
    /// column, because the lines of a card in a nested column do not wrap.
    pub(in crate::home::database) fn with_variants(
        &self,
        card: impl IntoElement,
        below: Option<impl IntoElement>,
        cx: &App,
    ) -> AnyElement {
        let drop_downs = self.variants.drop_downs(cx);
        if drop_downs.is_empty() && below.is_none() {
            return card.into_any_element();
        }
        let names = match &self.card {
            EntryCard::Item(item) if !item.is_unique => {
                let selectors = item.variants.iter();
                selectors.map(|selector| selector.label.clone()).collect()
            }
            _ => slot_labels(&drop_downs.iter().map(|(slot, _)| *slot).collect::<Vec<_>>()),
        };
        let label = |text: String| {
            div()
                .flex_none()
                .min_w(px(LABEL_PX))
                .text_color(Theme::get(cx).colors.text_muted)
                .child(text)
        };
        let has_rows = !drop_downs.is_empty();
        let rows = names.into_iter().zip(drop_downs);
        let rows = rows.map(|(text, (_, select))| {
            div()
                .flex()
                .items_center()
                .gap(px(LABEL_GAP_PX))
                .child(label(text))
                .child(select.flex_1().min_w_0())
        });
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(has_rows.then(|| {
                div()
                    .w(px(MAX_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(rows)
            }))
            .child(card)
            .children(below)
            .into_any_element()
    }
}

impl DatabasePage {
    /// The search whose text the shown variant has: the search of the list, or the one of the
    /// overview that found the entry.
    pub(in crate::home::database) fn variant_search(&self) -> &str {
        let place = &self.shown.place;
        if self.is_searching() {
            &place.search
        } else {
            &place.found_by
        }
    }

    /// The search that opens another entry at the enchantment that shows. `None` when the entry is
    /// not a cluster jewel.
    pub(in crate::home::database) fn enchantment_search(&self) -> Option<String> {
        match &self.entry()?.card {
            EntryCard::Item(item) => item.enchantment_search(),
            _ => None,
        }
    }

    /// Shows another variant of the same item. The drop-downs and the open sections stay.
    pub(in crate::home::database) fn show_variant(
        &mut self,
        entry: LoadedEntry,
        cx: &mut Context<Self>,
    ) {
        let sections = &entry.details.sections;
        let is_other = self.entry().is_some_and(|view| view.sections != *sections);
        let linked = is_other.then(|| self.linked_rows(sections));
        let Some(view) = self.entry_mut() else {
            return;
        };
        let titles = |sections: &[DetailSection]| -> Vec<String> {
            let sections = sections.iter();
            sections.map(|section| section.title.clone()).collect()
        };
        if titles(&view.sections) != titles(&entry.details.sections) {
            view.open_sections = open_at_first(&entry.details.sections);
        }
        if let Some(linked) = linked {
            // The positions of the modifiers are other ones.
            view.open_affixes.clear();
            view.linked = linked;
            view.closed_effects = closed_groups(&entry.details.sections);
            if let Some(odds) = &mut view.odds {
                odds.restart(&entry.details.sections);
            }
        }
        view.card = entry.details.card;
        view.sections = entry.details.sections;
        view.item_art = entry.item_art;
        view.sync_variants(cx);
    }

    fn choose_variant(&mut self, slot: VariantSlot, variant: u32, cx: &mut Context<Self>) {
        let Some(view) = self.entry() else {
            return;
        };
        let EntryCard::Item(item) = &view.card else {
            return;
        };
        let choice = VariantChoice::Selected {
            raw: item.raw.clone(),
            slot,
            variant,
        };
        let Some(id) = self.selected_id().filter(|id| id.key == view.row.entry.key) else {
            return;
        };
        let request = self.query_entry(id, choice, cx);
        self.details.task = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Some(entry)) => {
                        this.show_variant(entry, cx);
                        this.load_price(cx);
                    }
                    Err(error) => this.details.state = DetailsState::Failed(error.to_string()),
                    Ok(None) => {}
                }
                cx.notify();
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_variants_have_numbers() {
        use VariantSlot::{Alt, Primary, Version};
        assert_eq!(slot_labels(&[Version, Primary]), ["Version", "Variant"]);
        assert_eq!(slot_labels(&[Primary, Alt(1)]), ["Variant 1", "Variant 2"]);
    }
}
