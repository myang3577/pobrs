//! The details of the selected entry.

use std::sync::Arc;

use gpui::{Context, ScrollHandle, Task, Window};
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::database::{
    DatabaseCategory, DetailSection, EntryCard, EntryDetails, EntryId, PoolPart, SectionBody,
    VariantChoice,
};
use pob_session::{BuildSession, SessionError};
use rustc_hash::FxHashSet;

use super::DatabasePage;
use super::catalog::Row;
use super::gem::GemControls;
use super::modifiers::{CurrencyChoice, OddsView, SectionSearches};
use super::sections::links::LinkedRows;
use super::sections::quality::closed_groups;
use super::sections::wiki::EntryWiki;
use super::unique::{EntryPrice, MAX_OPEN_ROWS};
use crate::assets::item_art::{ItemArtAsset, card_manifests};
use crate::assets::row_icon::{PageTreeArt, tree_art};
use crate::tabs::items::controls::variants::VariantControls;
use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::tabs::tree::recipe::SpriteIcons;
use crate::widgets::gem_tooltip::{GemTooltipArt, load_gem_art};
use crate::widgets::passive_tooltip::RecipeIngredient;

/// A section with more links opens only on a click, because each frame draws all of them.
pub(super) const MAX_OPEN_LINKS: usize = 200;

/// What the right side of the page shows.
#[derive(Default)]
pub(super) struct Details {
    /// The entry that the user selected last. Its details show when they are loaded.
    requested: Option<EntryId>,
    /// The search whose text the variant of the item has.
    search: String,
    /// The variant that the requested entry opens with, when a place has one.
    pub(super) variant: Option<VariantChoice>,
    pub(super) state: DetailsState,
    pub(super) scroll: ScrollHandle,
    pub(super) task: Option<Task<()>>,
}

/// The details that show. The last entry shows until the next one is loaded.
#[derive(Default)]
pub(super) enum DetailsState {
    #[default]
    Empty,
    Ready(Box<EntryView>),
    Failed(String),
}

/// An entry with its details.
pub(super) struct EntryView {
    pub(super) category: DatabaseCategory,
    pub(super) row: Arc<Row>,
    pub(super) card: EntryCard,
    pub(super) sections: Vec<DetailSection>,
    pub(super) manifest: Option<Arc<GameAssetManifest>>,
    pub(super) item_art: Option<ItemArtAsset>,
    /// What anoints the passive.
    pub(super) recipe: Vec<RecipeIngredient>,
    /// The level and the quality of a gem.
    pub(super) gem: Option<GemControls>,
    /// The variant and the version of an item.
    pub(super) variants: VariantControls,
    /// The price of a unique item, when poe.ninja can have one.
    pub(super) price: Option<EntryPrice>,
    /// The article of the wiki. `None` for an entry without a page.
    pub(super) wiki: Option<EntryWiki>,
    /// The sections that are open.
    pub(super) open_sections: FxHashSet<usize>,
    /// The affixes whose tiers show, by section and position.
    pub(super) open_affixes: FxHashSet<(usize, usize)>,
    /// The rows of the entries that the sections link to.
    pub(super) linked: LinkedRows,
    /// The groups of the effects of other entries that are closed.
    pub(super) closed_effects: FxHashSet<usize>,
    /// Horizontal scroll handles for each gem level table.
    pub(super) level_scrolls: Vec<ScrollHandle>,
    /// The odds of the modifiers of a type of item.
    pub(super) odds: Option<OddsView>,
    /// The searches of the long sections.
    pub(super) searches: SectionSearches,
}

/// The icons of the ingredients of an anoint.
#[derive(Default)]
struct RecipeIcons {
    icons: SpriteIcons,
    art: Option<PageTreeArt>,
}

impl RecipeIcons {
    fn ingredients(
        &mut self,
        recipe: &[String],
        manifest: Option<&GameAssetManifest>,
    ) -> Vec<RecipeIngredient> {
        let art = self.art.as_ref();
        self.icons.ingredients(
            recipe,
            manifest,
            art.map(|(art, pixmaps)| (&**art, &**pixmaps)),
        )
    }
}

/// The details of an entry with their art, before the page shows them.
pub(super) struct LoadedEntry {
    pub(super) details: EntryDetails,
    manifest: Option<Arc<GameAssetManifest>>,
    pub(super) item_art: Option<ItemArtAsset>,
    gem_art: Option<GemTooltipArt>,
    recipe_icons: RecipeIcons,
    /// The currency that the odds of modifiers can use.
    currency: Vec<CurrencyChoice>,
}

impl LoadedEntry {
    /// Reads the entry `id` of `game` at the variant of `choice`. `None` when the game data does
    /// not have it.
    fn read(
        session: &BuildSession,
        game: Game,
        (id, choice): (&EntryId, &VariantChoice),
        art_cache: &TreeArtCache,
    ) -> Result<Option<Self>, SessionError> {
        let Some(details) = session.database_details(game, id, choice)? else {
            return Ok(None);
        };
        let manifest = || session.assets().game_asset_manifest(game).ok().flatten();
        let mut gem_art = None;
        let mut recipe_icons = RecipeIcons::default();
        let (manifest, item_art) = match &details.card {
            EntryCard::Item(item) => {
                let source = ItemArtSource {
                    base_name: Some(&item.base_name),
                    base_id: item.base_id.as_deref(),
                    ..ItemArtSource::text(&item.raw)
                };
                card_manifests(session, game, source)
            }
            EntryCard::Gem(gem) => {
                gem_art = load_gem_art(session, game, &gem.name, Some(&gem.skill_id));
                (manifest(), None)
            }
            EntryCard::Passive(passive) if !passive.node.recipe.is_empty() => {
                let manifest = manifest();
                recipe_icons.art = tree_art(session, game, art_cache);
                // The images decode here, and not on the UI thread.
                recipe_icons.ingredients(&passive.node.recipe, manifest.as_deref());
                (manifest, None)
            }
            EntryCard::Passive(_)
            | EntryCard::AtlasPassive(_)
            | EntryCard::Keyword(_)
            | EntryCard::Tattoo { .. }
            | EntryCard::Text(_) => (manifest(), None),
        };
        let currency = match id.category {
            DatabaseCategory::Modifiers => CurrencyChoice::read(session, game)?,
            _ => Vec::new(),
        };
        Ok(Some(Self {
            details,
            manifest,
            item_art,
            gem_art,
            recipe_icons,
            currency,
        }))
    }

    /// The view of the entry of `category`, whose row is `row`.
    fn into_view(
        mut self,
        category: DatabaseCategory,
        row: Arc<Row>,
        linked: LinkedRows,
        game: Game,
        window: &mut Window,
        cx: &mut Context<DatabasePage>,
    ) -> EntryView {
        let EntryDetails { card, sections } = self.details;
        let recipe = match &card {
            EntryCard::Passive(passive) => self
                .recipe_icons
                .ingredients(&passive.node.recipe, self.manifest.as_deref()),
            _ => Vec::new(),
        };
        let gem = match &card {
            EntryCard::Gem(gem) => Some(GemControls::new(gem, self.gem_art, game, window, cx)),
            _ => None,
        };
        let level_scrolls = sections
            .iter()
            .find_map(|section| match &section.body {
                SectionBody::GemLevels(tables) => Some(tables.len()),
                _ => None,
            })
            .map_or_else(Vec::new, |count| {
                (0..count).map(|_| ScrollHandle::new()).collect()
            });
        let odds = OddsView::new(category, &sections, self.currency, window, cx);
        let searches = SectionSearches::new(&sections, window, cx);
        let closed_effects = closed_groups(&sections);
        let mut view = EntryView {
            category,
            row,
            open_sections: open_at_first(&sections),
            card,
            sections,
            manifest: self.manifest,
            item_art: self.item_art,
            recipe,
            gem,
            variants: VariantControls::default(),
            price: None,
            wiki: None,
            open_affixes: FxHashSet::default(),
            linked,
            closed_effects,
            level_scrolls,
            odds,
            searches,
        };
        view.sync_variants(cx);
        view
    }
}

impl DatabasePage {
    /// Loads the details of the selected entry, unless they show or load now. Another search can
    /// find another variant of the same item.
    pub(super) fn load_details(&mut self, window: &Window, cx: &mut Context<Self>) {
        let requested = self.selected_id();
        let search = self.variant_search().trim().to_owned();
        let is_new_search = !search.is_empty() && search != self.details.search;
        if requested == self.details.requested && !(is_new_search && self.can_have_variants()) {
            return;
        }
        let Some((id, row)) = requested.and_then(|id| {
            let row = self.row(&id)?;
            Some((id, row))
        }) else {
            // An entry without a row can get one when the entries load.
            self.details.requested = None;
            self.details.state = DetailsState::Empty;
            self.details.task = None;
            return;
        };
        self.details.requested = Some(id.clone());
        self.details.search.clone_from(&search);
        let game = self.shown.game;
        let category = id.category;
        self.details.variant = self.shown.place.variant.take();
        let choice = self.details.variant.clone();
        let choice = choice.unwrap_or(VariantChoice::Found(search));
        let request = self.query_entry(id, choice, cx);
        self.details.task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.show_loaded(result, category, row, game, window, cx);
                this.load_price(cx);
                this.load_wiki(category, cx);
                cx.notify();
            });
        }));
    }

    /// Reads the entry `id` at the variant of `choice` on the background executor.
    pub(super) fn query_entry(
        &self,
        id: EntryId,
        choice: VariantChoice,
        cx: &mut Context<Self>,
    ) -> Task<Result<Option<LoadedEntry>, SessionError>> {
        let game = self.shown.game;
        let art_cache = cx.default_global::<TreeArtCache>().clone();
        self.session.read(cx).query(
            move |session| LoadedEntry::read(session, game, (&id, &choice), &art_cache),
            cx,
        )
    }

    fn show_loaded(
        &mut self,
        result: Result<Option<LoadedEntry>, SessionError>,
        category: DatabaseCategory,
        row: Arc<Row>,
        game: Game,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.entry();
        self.details.state = match (result, shown) {
            (Ok(Some(entry)), Some(view)) if Arc::ptr_eq(&view.row, &row) => {
                self.show_variant(entry, cx);
                return;
            }
            (Ok(Some(entry)), _) => {
                let linked = self.linked_rows(&entry.details.sections);
                let view = entry.into_view(category, row, linked, game, window, cx);
                DetailsState::Ready(Box::new(view))
            }
            (Ok(None), _) => DetailsState::Empty,
            (Err(error), _) => DetailsState::Failed(error.to_string()),
        };
        self.details.scroll.set_offset(gpui::Point::default());
    }

    /// Whether the selected entry has variants, or still loads.
    fn can_have_variants(&self) -> bool {
        let shown = self.entry().filter(|view| {
            let selected = self.shown.place.selected.as_ref();
            selected == Some(&view.row.entry.key)
        });
        shown.is_none_or(
            |view| matches!(&view.card, EntryCard::Item(item) if !item.variants.is_empty()),
        )
    }

    /// The entry that shows.
    pub(super) fn entry(&self) -> Option<&EntryView> {
        match &self.details.state {
            DetailsState::Ready(view) => Some(view),
            DetailsState::Empty | DetailsState::Failed(_) => None,
        }
    }

    /// The entry that shows, to change it.
    pub(super) fn entry_mut(&mut self) -> Option<&mut EntryView> {
        match &mut self.details.state {
            DetailsState::Ready(view) => Some(view),
            DetailsState::Empty | DetailsState::Failed(_) => None,
        }
    }

    /// Opens or closes the section `index`.
    pub(super) fn toggle_section(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(view) = self.entry_mut() {
            toggle(&mut view.open_sections, index);
            cx.notify();
        }
    }

    /// Shows or hides the tiers of the affix `index` of the section `section`.
    pub(super) fn toggle_affix(&mut self, section: usize, index: usize, cx: &mut Context<Self>) {
        if let Some(view) = self.entry_mut() {
            toggle(&mut view.open_affixes, (section, index));
            cx.notify();
        }
    }
}

pub(super) fn toggle<T: std::hash::Hash + Eq>(set: &mut FxHashSet<T>, value: T) {
    if !set.remove(&value) {
        set.insert(value);
    }
}

/// The sections that are open when the entry opens.
pub(super) fn open_at_first(sections: &[DetailSection]) -> FxHashSet<usize> {
    // The normal modifiers come first. The other origins are behind their titles.
    let is_current = |section: &DetailSection| {
        matches!(
            section.body,
            SectionBody::Affixes { .. }
                | SectionBody::Modifiers {
                    is_legacy: false,
                    ..
                }
        )
    };
    let first = sections.iter().position(is_current);
    let is_open = |index: usize, section: &DetailSection| match section.body {
        SectionBody::Affixes { pool, .. } => {
            Some(index) == first || pool == Some(PoolPart::Influence)
        }
        SectionBody::Modifiers { .. } => Some(index) == first,
        SectionBody::Links(ref links) => links.len() <= MAX_OPEN_LINKS,
        SectionBody::Conquered(ref passives) => passives.len() <= MAX_OPEN_ROWS,
        SectionBody::Lines(_)
        | SectionBody::Table(_)
        | SectionBody::GemLevels(_)
        | SectionBody::Quality { .. }
        | SectionBody::Effects { .. }
        | SectionBody::Foulborn(_) => true,
    };
    let open = sections.iter().enumerate();
    open.filter(|(index, section)| is_open(*index, section))
        .map(|(index, _)| index)
        .collect()
}
