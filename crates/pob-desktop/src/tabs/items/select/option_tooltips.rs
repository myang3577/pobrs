//! Tooltips of the options of the Items tab drop-downs. An item option shows the card of the item
//! and its stat changes in the slot (`ItemSlotControl.lua:58-66`). A modifier option shows its
//! lines and the stat changes of the item with it (`ItemsTabClass:AddModComparisonTooltip`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, WeakEntity, div,
};
use pob_build::{ComparedItem, ItemAffixPreviews, PreviewStatDelta};
use pob_core::item::card::ItemCard;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::{BuildSession, SessionError};
use rubigo::{Select, Theme};

use crate::session::SessionController;
use crate::widgets::item_card::{ItemCardView, ItemDiffSection};
use crate::widgets::stat_deltas::render_stat_diff_section;
use crate::widgets::tooltip_box;

/// The item texts after modifier options, by the keys of the options.
pub(in crate::tabs::items) type PreviewQuery =
    Arc<dyn Fn(&BuildSession, &[String]) -> Result<ItemAffixPreviews, SessionError> + Send + Sync>;

/// What an option of a drop-down shows when the pointer is over it.
#[derive(Clone)]
pub(in crate::tabs::items) enum TooltipOption {
    /// A build item that the drop-down puts in `slot`.
    Item {
        /// ID of the build item.
        id: u32,
        /// Item text.
        raw: String,
        /// Computed card of the item.
        card: Option<Box<ItemCard>>,
        /// The slot of the drop-down.
        slot: String,
    },
    /// A modifier that the option adds to the item.
    Modifier {
        /// Key of the option in the [`PreviewQuery`].
        key: String,
        /// The lines of the modifier.
        lines: Vec<String>,
    },
}

impl TooltipOption {
    fn key(&self) -> String {
        match self {
            Self::Item { id, slot, .. } => format!("{slot}:{id}"),
            Self::Modifier { key, .. } => key.clone(),
        }
    }
}

#[derive(Default)]
struct State {
    options: Vec<Option<TooltipOption>>,
    query: Option<PreviewQuery>,
    manifest: Option<Arc<GameAssetManifest>>,
    revision: u64,
    loaded: HashMap<String, Vec<ItemDiffSection>>,
    in_flight: HashSet<String>,
}

/// The tooltips of the options of one drop-down, which the drop-down reads when the pointer is
/// over an option.
#[derive(Clone, Default)]
pub(in crate::tabs::items) struct OptionTooltips(Rc<RefCell<State>>);

impl OptionTooltips {
    /// `select` with these tooltips on its options. `owner` draws again when stat changes come.
    pub(in crate::tabs::items) fn attach<V: 'static>(
        &self,
        select: Select,
        session: Entity<SessionController>,
        owner: WeakEntity<V>,
    ) -> Select {
        let state = Rc::clone(&self.0);
        select.option_tooltip(move |index, _, cx| tooltip(&state, index, (&session, &owner), cx))
    }

    /// Shows modifier `options`, one `(key, lines)` for each entry of the drop-down (`None` for an
    /// entry without a tooltip), at build `revision`. `query` gives the item text after each
    /// modifier.
    pub(in crate::tabs::items) fn set_modifiers(
        &self,
        options: impl IntoIterator<Item = Option<(String, Vec<String>)>>,
        query: PreviewQuery,
        revision: u64,
    ) {
        let options = options
            .into_iter()
            .map(|option| option.map(|(key, lines)| TooltipOption::Modifier { key, lines }))
            .collect();
        self.set(options, Some(query), (revision, None));
    }

    /// Shows `options`, one for each entry of the drop-down (`None` for an entry without a
    /// tooltip), at build `revision`. `query` gives the item texts after modifier options.
    pub(in crate::tabs::items) fn set(
        &self,
        options: Vec<Option<TooltipOption>>,
        query: Option<PreviewQuery>,
        (revision, manifest): (u64, Option<Arc<GameAssetManifest>>),
    ) {
        let mut state = self.0.borrow_mut();
        if state.revision != revision {
            state.revision = revision;
            state.loaded.clear();
            state.in_flight.clear();
        }
        state.options = options;
        state.query = query;
        state.manifest = manifest;
    }
}

fn tooltip<V: 'static>(
    state: &Rc<RefCell<State>>,
    index: usize,
    owner: (&Entity<SessionController>, &WeakEntity<V>),
    cx: &mut App,
) -> Option<AnyElement> {
    let (option, diffs, manifest, start) = {
        let mut guard = state.borrow_mut();
        let option = guard.options.get(index).cloned().flatten()?;
        let key = option.key();
        let diffs = guard.loaded.get(&key).cloned();
        let start = diffs.is_none() && guard.in_flight.insert(key);
        (
            option,
            diffs.unwrap_or_default(),
            guard.manifest.clone(),
            start,
        )
    };
    if start {
        load(state, &option, owner, cx);
    }
    let theme = Theme::get(cx);
    Some(match option {
        TooltipOption::Item { raw, card, .. } => ItemCardView::new(raw, card.map(|card| *card))
            .id("option-item-card")
            .manifest(manifest)
            .diffs(diffs)
            .into_any_element(),
        TooltipOption::Modifier { lines, .. } => {
            let deltas: Vec<PreviewStatDelta> = diffs
                .into_iter()
                .next()
                .map_or_default(|section| section.deltas);
            tooltip_box(cx)
                .debug_selector(|| "option-modifier-tooltip".to_owned())
                .children(lines.into_iter().map(|line| div().child(line)))
                .children(render_stat_diff_section(
                    "Adding this mod will give",
                    &deltas,
                    theme,
                ))
                .into_any_element()
        }
    })
}

/// Calculates the stat changes of `option` on the background executor.
fn load<V: 'static>(
    state: &Rc<RefCell<State>>,
    option: &TooltipOption,
    (session, owner): (&Entity<SessionController>, &WeakEntity<V>),
    cx: &mut App,
) {
    let key = option.key();
    let revision = state.borrow().revision;
    let query = state.borrow().query.clone();
    let option = option.clone();
    let (state, session, owner) = (Rc::clone(state), session.clone(), owner.clone());
    cx.defer(move |cx| {
        let task = session.read(cx).query(
            move |session| {
                let (item, slot) = match &option {
                    TooltipOption::Item { id, slot, .. } => {
                        (ComparedItem::Id(*id), Some(slot.clone()))
                    }
                    TooltipOption::Modifier { key, .. } => {
                        let Some(query) = query else {
                            return Ok(Vec::new());
                        };
                        let previews = query(session, std::slice::from_ref(key))?;
                        let Some(Some(text)) = previews.texts.into_iter().next() else {
                            return Ok(Vec::new());
                        };
                        (ComparedItem::Text(text), previews.slot)
                    }
                };
                session.compare_item(&item, slot.as_deref())
            },
            cx,
        );
        cx.spawn(async move |cx| {
            let result = task.await;
            cx.update(|cx| {
                let mut guard = state.borrow_mut();
                if guard.revision != revision {
                    return;
                }
                guard.in_flight.remove(&key);
                let sections = result
                    .map_or_default(|comparisons| ItemDiffSection::from_comparisons(&comparisons));
                guard.loaded.insert(key, sections);
                drop(guard);
                let _ = owner.update(cx, |_, cx| cx.notify());
            });
        })
        .detach();
    });
}
