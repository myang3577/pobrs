//! Tooltips of the options of the modifier drop-downs of the Gear page. An option shows its lines
//! and the stat changes of the item with it (`ItemsTabClass:AddModComparisonTooltip`).
//!
//! As [`ItemPreview`](crate::widgets::item_card::ItemPreview), only the option that the pointer
//! stays on is calculated, after a short delay.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Subscription,
    Task, WeakEntity, div,
};
use pob_build::{ItemAffixPreviews, ItemComparison, PreviewStatDelta};
use pob_session::{BuildSession, SessionError};
use rubigo::{Select, SelectEvent, Theme};

use crate::session::SessionController;
use crate::widgets::item_card::{COMPARE_DELAY, ItemDiffSection, delayed_query};
use crate::widgets::keywords::KeywordText;
use crate::widgets::stat_deltas::render_stat_diff_section;
use crate::widgets::tooltip_box;

/// The item texts after modifier options, by the keys of the options.
pub(in crate::tabs::items) type PreviewQuery =
    Arc<dyn Fn(&BuildSession, &[String]) -> Result<ItemAffixPreviews, SessionError> + Send + Sync>;

/// A modifier that an option of a drop-down adds to the item.
#[derive(Clone)]
struct ModifierOption {
    /// Key of the option in the [`PreviewQuery`].
    key: String,
    /// The lines of the modifier.
    lines: Vec<String>,
}

#[derive(Default)]
struct State {
    options: Vec<Option<ModifierOption>>,
    query: Option<PreviewQuery>,
    revision: u64,
    loaded: HashMap<String, Vec<ItemDiffSection>>,
    /// The key of the pointed option whose stat changes wait for the delay or calculate, and the
    /// task. Dropping the task stops it.
    pending: Option<(String, Task<()>)>,
    /// Drops the pending task when the pointer leaves its option or the drop-down closes.
    pointed: Option<Subscription>,
}

impl State {
    fn key_at(&self, index: usize) -> Option<String> {
        Some(self.options.get(index)?.as_ref()?.key.clone())
    }

    /// The pending task, unless it calculates the option at `index`.
    fn take_other_pending(&mut self, index: Option<usize>) -> Option<(String, Task<()>)> {
        let pointed = index.and_then(|index| self.key_at(index));
        let same = self
            .pending
            .as_ref()
            .is_some_and(|(key, _)| Some(key) == pointed.as_ref());
        if same { None } else { self.pending.take() }
    }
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
        cx: &mut Context<Select>,
    ) -> Select {
        let weak = Rc::downgrade(&self.0);
        let pointed = cx.subscribe_self(move |_, event: &SelectEvent, _| {
            let (SelectEvent::Point(index), Some(state)) = (event, weak.upgrade()) else {
                return;
            };
            let canceled = state.borrow_mut().take_other_pending(*index);
            drop(canceled);
        });
        self.0.borrow_mut().pointed = Some(pointed);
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
        let mut state = self.0.borrow_mut();
        let canceled = if state.revision == revision {
            None
        } else {
            state.revision = revision;
            state.loaded.clear();
            state.pending.take()
        };
        state.options = options
            .into_iter()
            .map(|option| option.map(|(key, lines)| ModifierOption { key, lines }))
            .collect();
        state.query = Some(query);
        drop(state);
        drop(canceled);
    }
}

fn tooltip<V: 'static>(
    state: &Rc<RefCell<State>>,
    index: usize,
    owner: (&Entity<SessionController>, &WeakEntity<V>),
    cx: &mut App,
) -> Option<AnyElement> {
    let (option, diffs) = {
        let guard = state.borrow();
        let option = guard.options.get(index).cloned().flatten()?;
        let diffs = guard.loaded.get(&option.key).cloned();
        (option, diffs)
    };
    if diffs.is_none() {
        load(state, &option, owner, cx);
    }
    let deltas: Vec<PreviewStatDelta> = diffs
        .unwrap_or_default()
        .into_iter()
        .next()
        .map_or_default(|section| section.deltas);
    let tooltip =
        tooltip_box(cx)
            .debug_selector(|| "option-modifier-tooltip".to_owned())
            .children(option.lines.into_iter().enumerate().map(|(index, line)| {
                div().child(KeywordText::new(("option-mod-line", index), line))
            }))
            .children(render_stat_diff_section(
                "Adding this mod will give",
                &deltas,
                Theme::get(cx),
            ));
    Some(tooltip.into_any_element())
}

/// Calculates the stat changes of `option` on the background executor after a short delay,
/// unless they already wait or calculate. It drops the pending task of another option.
fn load<V: 'static>(
    state: &Rc<RefCell<State>>,
    option: &ModifierOption,
    (session, owner): (&Entity<SessionController>, &WeakEntity<V>),
    cx: &mut App,
) {
    let key = option.key.clone();
    let (revision, query) = {
        let guard = state.borrow();
        if guard
            .pending
            .as_ref()
            .is_some_and(|(pending, _)| *pending == key)
        {
            return;
        }
        let Some(query) = guard.query.clone() else {
            return;
        };
        (guard.revision, query)
    };
    let (weak, session, owner) = (Rc::downgrade(state), session.clone(), owner.clone());
    let (task_key, option_key) = (key.clone(), key.clone());
    let task = cx.spawn(async move |cx| {
        let work = move |session: &BuildSession| comparisons(session, &option_key, &query);
        let result = delayed_query(&session, COMPARE_DELAY, work, cx).await;
        let sections =
            result.map_or_default(|comparisons| ItemDiffSection::from_comparisons(&comparisons));
        cx.update(|cx| {
            if store(&weak, revision, task_key, sections) {
                let _ = owner.update(cx, |_, cx| cx.notify());
            }
        });
    });
    let canceled = state.borrow_mut().pending.replace((key, task));
    drop(canceled);
}

/// Keeps the stat changes of option `key` that a task calculated at build `revision`. `false`
/// when the tooltips are gone or the build changed.
fn store(
    state: &Weak<RefCell<State>>,
    revision: u64,
    key: String,
    sections: Vec<ItemDiffSection>,
) -> bool {
    let Some(state) = state.upgrade() else {
        return false;
    };
    let mut guard = state.borrow_mut();
    if guard.revision != revision {
        return false;
    }
    guard.loaded.insert(key, sections);
    true
}

/// The stat changes of the item with the modifier of option `key` against the item without it in
/// the same place.
fn comparisons(
    session: &BuildSession,
    key: &String,
    query: &PreviewQuery,
) -> Result<Vec<ItemComparison>, SessionError> {
    let previews = query(session, std::slice::from_ref(key))?;
    let Some(Some(modified)) = previews.texts.first() else {
        return Ok(Vec::new());
    };
    session.compare_item_mod(&previews.base, modified, previews.slot.as_deref())
}

#[cfg(test)]
mod tests {
    use gpui::Task;

    use super::{ModifierOption, State};

    fn modifiers(keys: &[&str]) -> State {
        let option = |key: &&str| {
            Some(ModifierOption {
                key: (*key).to_owned(),
                lines: Vec::new(),
            })
        };
        State {
            options: keys.iter().map(option).collect(),
            pending: Some(("a".to_owned(), Task::ready(()))),
            ..State::default()
        }
    }

    fn pending_key(stale: Option<(String, Task<()>)>) -> Option<String> {
        stale.map(|(key, _)| key)
    }

    #[test]
    fn the_pending_calculation_stops_when_the_pointer_leaves_its_option() {
        let mut state = modifiers(&["a", "b"]);
        assert_eq!(pending_key(state.take_other_pending(Some(0))), None);
        assert!(state.pending.is_some(), "the pointed option keeps its task");
        assert_eq!(
            pending_key(state.take_other_pending(Some(1))),
            Some("a".to_owned())
        );
        assert!(state.pending.is_none());
    }

    #[test]
    fn the_pending_calculation_stops_when_the_drop_down_closes() {
        let mut state = modifiers(&["a"]);
        assert_eq!(
            pending_key(state.take_other_pending(None)),
            Some("a".to_owned())
        );
        assert!(state.pending.is_none());
    }
}
