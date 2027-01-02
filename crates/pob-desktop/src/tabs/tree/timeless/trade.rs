//! "Open Trade URL" of the Timeless Jewel finder (`TreeTab` `searchTradeButton`): a trade search
//! for jewels with the seeds of the results, which opens in the browser. Each click searches the
//! next seeds of the result list. Upstream also selects a range of rows with Shift+click; the
//! finder searches from the first result instead.

use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Styled, div, px};
use pob_core::Game;
use pob_trade::{TimelessTradeSearch, query_page_url, timeless_query, timeless_seeds_per_search};
use rubigo::{Button, Checkbox, Theme};

use super::state::TimelessFinderEntity;
use crate::dialogs::trade::site_controls::{SiteChanged, SiteControls};
use crate::dialogs::trade::{open_trade_page, tagged};

/// The trade controls of the finder.
pub(crate) struct TimelessTrade {
    site: Entity<SiteControls>,
    /// Search up to 180 stat filters at once, without the order of the results.
    most: bool,
    /// The results that the last search was of, and the first seed of the next search.
    next: Option<(ResultKey, usize)>,
    _subscription: gpui::Subscription,
}

/// What identifies a result list: its jewel type, socket, matches, and first seed.
type ResultKey = (u8, u32, usize, Option<u32>);

impl TimelessTrade {
    pub(crate) fn new(game: Game, cx: &mut Context<TimelessFinderEntity>) -> Self {
        let site = cx.new(|cx| SiteControls::new(game, cx));
        let subscription = cx.subscribe(&site, |_, _, _: &SiteChanged, cx| cx.notify());
        Self {
            site,
            most: false,
            next: None,
            _subscription: subscription,
        }
    }
}

impl TimelessFinderEntity {
    fn result_key(&self) -> Option<ResultKey> {
        let result = self.result.as_ref()?;
        Some((
            result.jewel_type,
            result.socket_node_id,
            result.total_matches,
            result.results.first().map(|row| row.seed),
        ))
    }

    /// The first seed of the next trade search of the current results.
    fn next_trade_row(&self) -> usize {
        match (&self.trade.next, self.result_key()) {
            (Some((key, next)), Some(current)) if *key == current => *next,
            _ => 0,
        }
    }

    /// Opens the trade search of the next seeds of the results.
    fn open_trade_url(&mut self, cx: &mut Context<Self>) {
        let (Some(result), Some(key)) = (self.result.as_ref(), self.result_key()) else {
            return;
        };
        let conqueror = self.current_jewel().and_then(|jewel| {
            let picked = self.current_conqueror()?;
            jewel.conquerors.iter().position(|c| c.name == picked.name)
        });
        let count =
            timeless_seeds_per_search((self.game, result.jewel_type), conqueror, self.trade.most);
        let mut start = self.next_trade_row();
        if start >= result.results.len() {
            start = 0;
        }
        let seeds: Vec<u32> = result
            .results
            .iter()
            .skip(start)
            .take(count)
            .map(|row| row.seed)
            .collect();
        // The finder saves the Devotion modifiers from 1, and 1 is any modifier.
        let devotion = [self.saved.devotion_variant1, self.saved.devotion_variant2]
            .map(|variant| variant.checked_sub(2).map(|index| index as usize));
        let realm = self.trade.site.read(cx).realm(cx);
        let status = SiteControls::status(cx);
        let league = SiteControls::league_of(&self.trade.site, cx);
        let search = TimelessTradeSearch {
            game: self.game,
            jewel_type: result.jewel_type,
            conqueror,
            seeds: &seeds,
            devotion,
            status,
        };
        let Some(query) = timeless_query(&search) else {
            return;
        };
        self.trade.next = Some((key, start + seeds.len()));
        open_trade_page(query_page_url(realm, &league, &query), cx);
        cx.notify();
    }

    /// The realm, league, and status, "Search maximum amount", and "Open Trade URL".
    pub(super) fn render_trade(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let has_results = self
            .result
            .as_ref()
            .is_some_and(|result| !result.results.is_empty());
        let label = if self.next_trade_row() > 0 {
            "Open Next Trade URL"
        } else {
            "Open Trade URL"
        };
        // Only the `PoE` 1 site is known to take more stat filters than it sorts.
        let most = (self.game == Game::Poe1).then(|| {
            let entity = cx.weak_entity();
            Checkbox::new("tf-trade-most", "Search maximum amount", self.trade.most).on_change(
                move |checked, _, cx| {
                    let checked = *checked;
                    let _ = entity.update(cx, |this, cx| {
                        this.trade.most = checked;
                        cx.notify();
                    });
                },
            )
        });
        let entity = cx.weak_entity();
        let open = Button::new("tf-trade-open", label)
            .disabled(!has_results)
            .tooltip(match self.game {
                Game::Poe1 => {
                    "Open a trade search for the matching jewel seeds and copy its URL. Searches \
                     10 seeds at a time in ranked order, or up to 180 with \"Search maximum \
                     amount\" enabled. Click again for the next batch."
                }
                Game::Poe2 => {
                    "Open a trade search for the matching jewel seeds and copy its URL. Searches \
                     10 seeds at a time in ranked order. Click again for the next batch."
                }
            })
            .on_click(move |_, _, cx| {
                let _ = entity.update(cx, Self::open_trade_url);
            });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .text_size(theme.text.compact)
            .child(self.trade.site.clone())
            .children(most)
            .child(tagged("tf-trade-open".to_owned(), open))
    }
}
