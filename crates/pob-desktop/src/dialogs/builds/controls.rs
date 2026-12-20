//! The sort list, game filter, search field, and build name field of [`super::BuildsModal`].

use gpui::{AppContext, Context, Entity, Subscription, Window};
use pob_core::Game;
use pob_session::settings::BuildSort;
use rubigo::{Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent};

use super::rules::{GAME_FILTERS, game_filter_label, search_placeholder};
use super::{BuildsModal, DialogBanner};
use crate::session::{SessionController, SessionEvent};

/// The controls of the dialog and their subscriptions.
pub(super) struct Controls {
    pub(super) sort_select: Entity<Select>,
    pub(super) game_select: Entity<Select>,
    pub(super) search_input: Entity<TextInput>,
    pub(super) save_input: Entity<TextInput>,
    pub(super) subscriptions: Vec<Subscription>,
}

fn select_index<T: PartialEq>(all: &[T], value: &T) -> Option<usize> {
    all.iter().position(|entry| entry == value)
}

impl Controls {
    pub(super) fn new(
        session: &Entity<SessionController>,
        game: Game,
        sort: BuildSort,
        initial_save_name: String,
        window: &mut Window,
        cx: &mut Context<BuildsModal>,
    ) -> Self {
        let sort_entries = BuildSort::ALL
            .into_iter()
            .map(|sort| SelectEntry::option(sort.label()))
            .collect();
        let sort_select = cx.new(|cx| {
            Select::new("builds-sort-select", sort_entries, cx)
                .aria_label("Sort builds")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(select_index(&BuildSort::ALL, &sort))
        });
        let game_entries = GAME_FILTERS
            .into_iter()
            .map(|game| SelectEntry::option(game_filter_label(game)))
            .collect();
        let game_select = cx.new(|cx| {
            Select::new("builds-game-select", game_entries, cx)
                .aria_label("Show builds of")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(Some(0))
        });
        let search_input = cx.new(|cx| {
            TextInput::search(window, cx)
                .placeholder(search_placeholder(game))
                .compact()
        });
        let save_input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx).compact();
            input.set_text(initial_save_name, cx);
            input
        });

        let subscriptions = vec![
            cx.observe(session, |_, _, cx| cx.notify()),
            cx.subscribe(session, |this, session, event, cx| {
                if *event == SessionEvent::LibraryChanged {
                    let folder = session.read(cx).build_session().library().user_folder();
                    this.show_user_folder(folder, cx);
                }
            }),
            cx.subscribe(&sort_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(ix) = *event
                    && let Some(&sort) = BuildSort::ALL.get(ix)
                {
                    this.apply_sort(sort, cx);
                }
            }),
            cx.subscribe(&game_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(ix) = *event
                    && let Some(&game) = GAME_FILTERS.get(ix)
                {
                    this.query.game = game;
                    cx.notify();
                }
            }),
            cx.subscribe_in(&search_input, window, |this, field, event, _, cx| {
                if *event == TextInputEvent::Change {
                    this.query.search = field.read(cx).text().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                &save_input,
                window,
                |this, _, event, window, cx| match *event {
                    TextInputEvent::Change => cx.notify(),
                    TextInputEvent::Submit => this.submit_save_form(window, cx),
                    TextInputEvent::Cancel => {}
                },
            ),
        ];
        Self {
            sort_select,
            game_select,
            search_input,
            save_input,
            subscriptions,
        }
    }
}

impl BuildsModal {
    /// Sorts the list by `sort` and remembers it for the next launch.
    pub(super) fn apply_sort(&mut self, sort: BuildSort, cx: &mut Context<Self>) {
        if self.query.sort == sort {
            return;
        }
        self.query.sort = sort;
        cx.notify();
        let remember = self
            .session
            .read(cx)
            .query(move |session| session.remember_build_sort(sort), cx);
        cx.spawn(async move |this, cx| {
            if let Err(err) = remember.await {
                let _ = this.update(cx, |modal, cx| {
                    modal.banner = Some(DialogBanner {
                        is_error: true,
                        message: err.to_string(),
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Shows the builds of `game` only, or of both games with `None`.
    pub fn set_game_filter(&mut self, game: Option<Game>, cx: &mut Context<Self>) {
        self.query.game = game;
        let index = select_index(&GAME_FILTERS, &game);
        self.game_select
            .update(cx, |select, cx| select.set_selected(index, cx));
        cx.notify();
    }
}
