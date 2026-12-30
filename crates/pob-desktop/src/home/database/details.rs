//! The details of the selected entry.

use std::sync::Arc;

use gpui::{Context, ScrollHandle, Task, Window};
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::database::{DetailSection, EntryCard, EntryDetails, EntryId, SectionBody};
use pob_session::{BuildSession, SessionError};
use rustc_hash::FxHashSet;

use super::DatabasePage;
use super::catalog::{PageTreeArt, Row, tree_art};
use super::gem::GemControls;
use super::quality::EffectList;
use crate::assets::item_art::{ItemArtAsset, card_manifests};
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
    pub(super) state: DetailsState,
    pub(super) scroll: ScrollHandle,
    task: Option<Task<()>>,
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
    pub(super) row: Arc<Row>,
    pub(super) card: EntryCard,
    pub(super) sections: Vec<DetailSection>,
    pub(super) manifest: Option<Arc<GameAssetManifest>>,
    pub(super) item_art: Option<ItemArtAsset>,
    /// What anoints the passive.
    pub(super) recipe: Vec<RecipeIngredient>,
    /// The level and the quality of a gem.
    pub(super) gem: Option<GemControls>,
    /// The sections that are open.
    pub(super) open_sections: FxHashSet<usize>,
    /// The affixes whose tiers show, by section and position.
    pub(super) open_affixes: FxHashSet<(usize, usize)>,
    /// The list of the additional quality effects of all gems.
    pub(super) effects: EffectList,
    /// Horizontal scroll handles for each gem level table.
    pub(super) level_scrolls: Vec<ScrollHandle>,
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
struct LoadedEntry {
    details: EntryDetails,
    manifest: Option<Arc<GameAssetManifest>>,
    item_art: Option<ItemArtAsset>,
    gem_art: Option<GemTooltipArt>,
    recipe_icons: RecipeIcons,
}

impl LoadedEntry {
    /// Reads the entry `id` of `game`. `None` when the game data does not have it.
    fn read(
        session: &BuildSession,
        game: Game,
        id: &EntryId,
        art_cache: &TreeArtCache,
    ) -> Result<Option<Self>, SessionError> {
        let Some(details) = session.database_details(game, id)? else {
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
            EntryCard::Passive(_) | EntryCard::Keyword(_) | EntryCard::Text(_) => {
                (manifest(), None)
            }
        };
        Ok(Some(Self {
            details,
            manifest,
            item_art,
            gem_art,
            recipe_icons,
        }))
    }

    /// The view of the entry, whose row is `row`.
    fn into_view(
        mut self,
        row: Arc<Row>,
        effects: EffectList,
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
        EntryView {
            row,
            open_sections: open_at_first(&sections),
            card,
            sections,
            manifest: self.manifest,
            item_art: self.item_art,
            recipe,
            gem,
            open_affixes: FxHashSet::default(),
            effects,
            level_scrolls,
        }
    }
}

impl DatabasePage {
    /// Loads the details of the selected entry, unless they show or load now.
    pub(super) fn load_details(&mut self, window: &Window, cx: &mut Context<Self>) {
        let requested = self.selected_id();
        if requested == self.details.requested {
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
        let game = self.shown.game;
        let art_cache = cx.default_global::<TreeArtCache>().clone();
        let request = self.session.read(cx).query(
            move |session| LoadedEntry::read(session, game, &id, &art_cache),
            cx,
        );
        self.details.task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.details.state = match result {
                    Ok(Some(entry)) => {
                        let effects = this.effect_list(&entry.details.sections);
                        let view = entry.into_view(row, effects, game, window, cx);
                        DetailsState::Ready(Box::new(view))
                    }
                    Ok(None) => DetailsState::Empty,
                    Err(error) => DetailsState::Failed(error.to_string()),
                };
                this.details.scroll.set_offset(gpui::Point::default());
                cx.notify();
            });
        }));
    }

    /// The entry that shows.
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
fn open_at_first(sections: &[DetailSection]) -> FxHashSet<usize> {
    // The modifiers of a drop come first. The other origins are behind their titles.
    let is_affixes = |section: &DetailSection| matches!(section.body, SectionBody::Affixes { .. });
    let first_affixes = sections.iter().position(is_affixes);
    let is_open = |index: usize, section: &DetailSection| match section.body {
        SectionBody::Affixes { .. } => Some(index) == first_affixes,
        SectionBody::Links(ref links) => links.len() <= MAX_OPEN_LINKS,
        SectionBody::Lines(_)
        | SectionBody::Table(_)
        | SectionBody::GemLevels(_)
        | SectionBody::Quality { .. }
        | SectionBody::GemEffects(_) => true,
    };
    let open = sections.iter().enumerate();
    open.filter(|(index, section)| is_open(*index, section))
        .map(|(index, _)| index)
        .collect()
}
