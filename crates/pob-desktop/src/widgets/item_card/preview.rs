//! The computed card, the stat changes, and the granted skills of a hovered or shown item,
//! fetched on the background executor after a short delay, so that a pointer that moves over a
//! list does not calculate each row.

use std::collections::BTreeMap;
use std::time::Duration;

use gpui::{AsyncApp, Context, Entity, Task};
use pob_build::{ComparedItem, ItemAffixPreviews};
use pob_core::item::card::ItemCard;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::views::items::BuildItemView;
use pob_session::{BuildSession, SessionError};

use super::ItemDiffSection;
use crate::session::SessionController;
use crate::widgets::gem_tooltip::{GemTooltipState, load_skill_tooltip};

/// Delay before the card of an item outside the build is calculated.
const CARD_DELAY: Duration = Duration::from_millis(100);
/// Delay before the stat changes of an item are calculated.
pub const COMPARE_DELAY: Duration = Duration::from_millis(150);

/// The item that a preview shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewTarget {
    /// Item text.
    pub raw: String,
    /// The item, as the comparison takes it.
    pub item: ComparedItem,
    /// The card of an item of the build. `None` asks the calculation for the card.
    pub card: Option<ItemCard>,
    /// Whether the preview calculates the stat changes of the item.
    pub compare: bool,
    /// The slot to compare, or `None` for each place that the item fits.
    pub slot: Option<String>,
    /// The resolved base name and base lines of an item whose variants have other bases.
    pub base: Option<(String, Vec<String>)>,
    /// Effective primary variant of the item, when known.
    pub selected_variant: Option<u32>,
}

impl PreviewTarget {
    /// The target with the resolved base of its item.
    #[must_use]
    pub fn with_base(mut self, base_name: &str, base_lines: &[String]) -> Self {
        self.base = Some((base_name.to_owned(), base_lines.to_vec()));
        self
    }

    /// The preview of build item `id`, with its known card.
    #[must_use]
    pub fn build_item(item: &BuildItemView, card: Option<ItemCard>, compare: bool) -> Self {
        Self {
            raw: item.raw.clone(),
            item: ComparedItem::Id(item.id),
            card,
            compare,
            slot: None,
            base: None,
            selected_variant: item.controls.selected_variant,
        }
    }

    /// The first item text of `previews`, compared in their slot.
    #[must_use]
    pub fn first_preview(previews: ItemAffixPreviews) -> Option<Self> {
        let raw = previews.texts.into_iter().flatten().next()?;
        let mut target = Self::text(&raw);
        target.slot = previews.slot;
        Some(target)
    }

    /// The preview of item text that is not in the build.
    #[must_use]
    pub fn text(raw: &str) -> Self {
        Self {
            raw: raw.to_owned(),
            item: ComparedItem::Text(raw.to_owned()),
            card: None,
            compare: true,
            slot: None,
            base: None,
            selected_variant: None,
        }
    }

    /// The information that identifies this item's art.
    pub(crate) fn art_source<'a>(&'a self, computed: Option<&'a ItemCard>) -> ItemArtSource<'a> {
        ItemArtSource {
            raw: &self.raw,
            base_name: self.base.as_ref().map(|(name, _)| name.as_str()),
            base_id: computed.and_then(|card| card.base_id.as_deref()),
            selected_variant: self.selected_variant,
        }
    }
}

/// The session of a preview, and the function that finds the preview in the view that owns it.
type Owner<'a, V> = (
    &'a Entity<SessionController>,
    fn(&mut V) -> &mut ItemPreview,
);

/// Runs `work` on the background executor after `delay`.
///
/// # Errors
///
/// Returns the error of `work`.
pub async fn delayed_query<T: Send + 'static>(
    session: &Entity<SessionController>,
    delay: Duration,
    work: impl FnOnce(&BuildSession) -> Result<T, SessionError> + Send + 'static,
    cx: &mut AsyncApp,
) -> Result<T, SessionError> {
    cx.background_executor().timer(delay).await;
    session
        .read_with(cx, |session, cx| session.query(work, cx))
        .await
}

/// The fetched card and stat changes of the current [`PreviewTarget`].
#[derive(Default)]
pub struct ItemPreview {
    target: Option<PreviewTarget>,
    revision: u64,
    card: Option<ItemCard>,
    diffs: Vec<ItemDiffSection>,
    card_task: Option<Task<()>>,
    diff_task: Option<Task<()>>,
    /// Gem tooltips of the granted skills, by skill ID and level.
    skill_tooltips: BTreeMap<(String, u32), GemTooltipState>,
}

impl ItemPreview {
    /// The shown item.
    #[must_use]
    pub const fn target(&self) -> Option<&PreviewTarget> {
        self.target.as_ref()
    }

    /// The card of the shown item: its known card, or the fetched card once it is there.
    #[must_use]
    pub fn card(&self) -> Option<&ItemCard> {
        let target = self.target.as_ref()?;
        target.card.as_ref().or(self.card.as_ref())
    }

    /// The stat changes of the shown item. Empty until they are there.
    #[must_use]
    pub fn diffs(&self) -> Vec<ItemDiffSection> {
        self.diffs.clone()
    }

    /// The gem tooltips of the skills that the shown item grants, in card order. A tooltip that
    /// is not there yet is loading.
    #[must_use]
    pub fn skills(&self) -> Vec<(String, GemTooltipState)> {
        self.card().map_or_default(|card| {
            card.granted_skills
                .iter()
                .map(|skill| {
                    let key = (skill.skill_id.clone(), skill.level);
                    let state = self.skill_tooltips.get(&key).cloned();
                    (
                        skill.skill_id.clone(),
                        state.unwrap_or(GemTooltipState::Loading),
                    )
                })
                .collect()
        })
    }

    /// Asks `work` for the texts of an item after candidate changes, and shows the first one.
    /// `access` finds this preview in the view `V` that owns it. Dropping the task stops it.
    pub fn show_first<V: 'static>(
        session: &Entity<SessionController>,
        work: impl FnOnce(&BuildSession) -> Result<ItemAffixPreviews, SessionError> + Send + 'static,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Task<()> {
        let task = session.read(cx).query(work, cx);
        let session = session.clone();
        cx.spawn(async move |view, cx| {
            let target = task.await.ok().and_then(PreviewTarget::first_preview);
            let _ = view.update(cx, |view, cx| {
                access(view).set(target.as_ref(), &session, access, cx);
                cx.notify();
            });
        })
    }

    /// Shows `target`, or nothing. The same target at the same build revision keeps its results;
    /// a new build revision calculates its stat changes again. `access` finds this preview in the
    /// view `V` that owns it.
    pub fn set<V: 'static>(
        &mut self,
        target: Option<&PreviewTarget>,
        session: &Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) {
        let revision = session.read(cx).build_revision();
        let same_item = self.target.as_ref() == target;
        if same_item && self.revision == revision {
            return;
        }
        if self.revision != revision {
            self.skill_tooltips.clear();
        }
        if !same_item {
            self.card = None;
            self.card_task = None;
            self.diffs.clear();
            self.target = target.cloned();
            self.fetch_card((session, access), cx);
        }
        self.fetch_skills((session, access), cx);
        self.revision = revision;
        self.diff_task = None;
        self.fetch_diffs((session, access), cx);
    }

    fn fetch_card<V: 'static>(&mut self, (session, access): Owner<'_, V>, cx: &mut Context<V>) {
        let Some(target) = self.target.as_ref().filter(|target| target.card.is_none()) else {
            return;
        };
        let raw = target.raw.clone();
        let session = session.clone();
        self.card_task = Some(cx.spawn(async move |view, cx| {
            let text = raw.clone();
            let query = delayed_query(
                &session,
                CARD_DELAY,
                move |session| session.item_card(&text),
                cx,
            );
            // Without game data the card shows the item text without computed values.
            let Ok(card) = query.await else {
                return;
            };
            let _ = view.update(cx, |view, cx| {
                let preview = access(view);
                if preview
                    .target
                    .as_ref()
                    .is_some_and(|target| target.raw == raw)
                {
                    preview.card = Some(card);
                    preview.fetch_skills((&session, access), cx);
                    cx.notify();
                }
            });
        }));
    }

    /// Loads the gem tooltips of the skills of the card that are not there yet.
    fn fetch_skills<V: 'static>(&mut self, (session, access): Owner<'_, V>, cx: &mut Context<V>) {
        let Some(card) = self.card() else {
            return;
        };
        let game = session.read(cx).active_game();
        let missing: Vec<(String, u32)> = card
            .granted_skills
            .iter()
            .map(|skill| (skill.skill_id.clone(), skill.level))
            .filter(|key| !self.skill_tooltips.contains_key(key))
            .collect();
        for key in missing {
            self.skill_tooltips
                .insert(key.clone(), GemTooltipState::Loading);
            let (skill_id, level) = key.clone();
            let task = load_skill_tooltip(session, game, skill_id, level, cx);
            cx.spawn(async move |view, cx| {
                let state = task.await;
                let _ = view.update(cx, |view, cx| {
                    access(view).skill_tooltips.insert(key, state);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn fetch_diffs<V: 'static>(&mut self, (session, access): Owner<'_, V>, cx: &mut Context<V>) {
        let Some(target) = self.target.clone().filter(|target| target.compare) else {
            return;
        };
        let session = session.clone();
        let revision = self.revision;
        self.diff_task = Some(cx.spawn(async move |view, cx| {
            let item = target.item.clone();
            let slot = target.slot.clone();
            let query = delayed_query(
                &session,
                COMPARE_DELAY,
                move |session| session.compare_item(&item, slot.as_deref()),
                cx,
            );
            let sections = query
                .await
                .map_or_default(|comparisons| ItemDiffSection::from_comparisons(&comparisons));
            let _ = view.update(cx, |view, cx| {
                let preview = access(view);
                if preview.target.as_ref() == Some(&target) && preview.revision == revision {
                    preview.diffs = sections;
                    cx.notify();
                }
            });
        }));
    }
}
