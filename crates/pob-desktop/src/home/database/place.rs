//! Where the user is in the database, as Back and Forward of the window show it again.

use gpui::{App, Context, Window};
use pob_session::database::{DatabaseCategory, EntryFilter, EntryId, VariantChoice};

use super::DatabasePage;
use super::overview::viewed::VIEW_TIME;

/// Where the user is in the database of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    /// The number of the visit. A place keeps it while the user searches or goes past entries.
    pub(super) visit: usize,
    /// The category whose list shows. `None` shows the overview.
    pub(super) category: Option<DatabaseCategory>,
    pub(super) search: String,
    /// The filter of the list. `None` shows all.
    pub(super) filter: Option<EntryFilter>,
    /// The key of the selected entry.
    pub(super) selected: Option<String>,
    /// The search of the overview that found the selected entry, or the one for the enchantment of
    /// the entry that has the link to it.
    pub(super) found_by: String,
    /// The chosen variant to show when the user returns to this unique.
    pub(super) variant: Option<VariantChoice>,
}

impl Place {
    /// The overview without a search.
    pub(super) const fn overview() -> Self {
        Self {
            visit: 0,
            category: None,
            search: String::new(),
            filter: None,
            selected: None,
            found_by: String::new(),
            variant: None,
        }
    }

    /// Whether `other` is this place or a later state of it, which takes its place in the history
    /// of the window.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        let visit = other.visit;
        self.visit == visit
            || Self {
                visit,
                ..self.clone()
            } == *other
    }
}

impl DatabasePage {
    /// The place that shows, with the variant and the enchantment that the user chose.
    pub(crate) fn place(&self) -> Place {
        let mut place = self.shown.place.clone();
        let key = place.selected.as_ref();
        // The last entry shows until the next one is loaded.
        let loaded = self.entry().filter(|view| key == Some(&view.row.entry.key));
        if let Some(view) = loaded {
            place.variant = view.chosen_variant();
            if let Some(search) = self.enchantment_search() {
                place.found_by = search;
            }
        } else if key.is_some() && place.variant.is_none() {
            place.variant.clone_from(&self.details.variant);
        }
        place
    }

    /// Shows `place` in a new visit.
    pub(super) fn go_to(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.shown.place = place;
        self.start_visit(cx);
        self.show_place(window, cx);
        self.focus_search(window, cx);
    }

    /// Shows `place` of the history of the window again.
    pub(crate) fn return_to(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.shown.place = place;
        self.selected_at = cx.background_executor().now();
        self.show_place(window, cx);
        self.focus_search(window, cx);
    }

    /// Makes the place that shows a new visit.
    pub(super) fn start_visit(&mut self, cx: &App) {
        self.visits += 1;
        self.shown.place.visit = self.visits;
        self.selected_at = cx.background_executor().now();
    }

    /// Starts a new visit when another entry than `left` is selected, and `left` showed long enough
    /// for a view. The entries that the user only went past are no visits.
    pub(super) fn count_visit(&mut self, left: Option<&EntryId>, cx: &App) {
        if left == self.selected_id().as_ref() {
            return;
        }
        let now = cx.background_executor().now();
        if now - self.selected_at >= VIEW_TIME {
            self.start_visit(cx);
        }
        self.selected_at = now;
    }
}
