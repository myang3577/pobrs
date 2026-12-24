//! Reusable Specter / Beast Library modal dialog (`Manage Spectres...` / `Manage Beasts...`).
//!
//! Shared by the Sidebar main-skill choices, the Calcs tab, and any other surface that edits the
//! build's Specter or Beast companion library.

mod columns;
mod stats;
mod tooltip;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::{MonsterLibrary, MonsterLibraryCatalog, MonsterOption};
use pob_core::Game;
use pob_session::views::skill_views::monsters::{
    DEFAULT_MONSTER_GEM_LEVEL, MonsterFilter, MonsterSearchMode, filter_monsters,
    monster_sort_options,
};
use rubigo::{Button, Modal, Select, SelectEntry, SelectEvent, TextInput, TextInputEvent, Theme};

use columns::{render_available_column, render_chosen_column};
use stats::render_stats_panel;

use crate::session::{EditOutcome, SessionController};
use crate::widgets::colors;

/// Events emitted by [`MonsterLibraryModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonsterLibraryEvent {
    /// User closed or finished saving the modal.
    Close,
}

/// Reusable 3-column Monster Library modal for editing build Specters or Beasts.
pub struct MonsterLibraryModal {
    session: Entity<SessionController>,
    pub(super) library: MonsterLibrary,
    game: Game,
    catalog: Option<MonsterLibraryCatalog>,
    pub(super) loading: bool,
    pub(super) load_error: Option<String>,
    saving: bool,
    save_error: Option<String>,
    draft: Vec<String>,
    pub(super) selected_chosen: Option<String>,
    pub(super) selected_source: Option<String>,
    inspected_id: Option<String>,
    pub(super) filter: MonsterFilter,
    gem_level: u32,
    pub(super) sort_select: Entity<Select>,
    pub(super) search_input: Entity<TextInput>,
    pub(super) search_mode_select: Entity<Select>,
    gem_level_input: Entity<TextInput>,
    pub(super) chosen_focus: FocusHandle,
    _load_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<MonsterLibraryEvent> for MonsterLibraryModal {}

impl MonsterLibraryModal {
    /// Creates a new Monster Library modal for `library`, loading the catalog asynchronously.
    pub fn new(
        session: Entity<SessionController>,
        library: MonsterLibrary,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (game, initial_draft) = read_initial_library(&session, library, cx);
        let (sort_select, search_input, search_mode_select, gem_level_input) =
            build_library_controls(game, window, cx);
        let subscriptions = subscribe_library_controls(
            &sort_select,
            &search_input,
            &search_mode_select,
            &gem_level_input,
            cx,
        );

        let query = session
            .read(cx)
            .query(move |session| session.list_monsters(game, library), cx);
        let load_task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |modal, cx| {
                modal.loading = false;
                match result {
                    Ok(catalog) => {
                        modal.catalog = Some(catalog);
                        modal.load_error = None;
                    }
                    Err(err) => {
                        modal.load_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        });

        let first_chosen = initial_draft.first().cloned();
        Self {
            session,
            library,
            game,
            catalog: None,
            loading: true,
            load_error: None,
            saving: false,
            save_error: None,
            draft: initial_draft,
            selected_chosen: first_chosen.clone(),
            selected_source: None,
            inspected_id: first_chosen,
            filter: MonsterFilter::default(),
            gem_level: DEFAULT_MONSTER_GEM_LEVEL,
            sort_select,
            search_input,
            search_mode_select,
            gem_level_input,
            chosen_focus: cx.focus_handle().tab_stop(true),
            _load_task: Some(load_task),
            _subscriptions: subscriptions,
        }
    }

    /// Which library this modal is editing.
    #[must_use]
    pub const fn library(&self) -> MonsterLibrary {
        self.library
    }

    /// Current draft list of monster IDs.
    #[must_use]
    pub fn draft_ids(&self) -> &[String] {
        &self.draft
    }

    /// Search text input entity.
    #[must_use]
    pub const fn search_input(&self) -> &Entity<TextInput> {
        &self.search_input
    }

    /// Gem level input entity.
    #[must_use]
    pub const fn gem_level_input(&self) -> &Entity<TextInput> {
        &self.gem_level_input
    }

    pub(super) fn select_chosen(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_chosen = Some(id.clone());
        self.inspected_id = Some(id);
        cx.notify();
    }

    pub(super) fn select_source(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_source = Some(id.clone());
        self.inspected_id = Some(id);
        cx.notify();
    }

    pub(super) fn can_add_selected(&self, visible: &[&MonsterOption]) -> bool {
        self.selected_source.as_deref().is_some_and(|selected| {
            visible.iter().any(|m| m.id == selected) && !self.draft.iter().any(|id| id == selected)
        })
    }

    pub(super) fn add_selected_source(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_source.clone() {
            self.add_monster_id(id, cx);
        }
    }

    pub(super) fn add_monster_id(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.draft.iter().any(|existing| existing == &id) {
            self.draft.push(id.clone());
        }
        self.selected_chosen = Some(id.clone());
        self.inspected_id = Some(id);
        cx.notify();
    }

    pub(super) fn remove_selected_chosen(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(selected) = self.selected_chosen.clone() else {
            return false;
        };
        let Some(pos) = self.draft.iter().position(|id| id == &selected) else {
            return false;
        };
        self.draft.remove(pos);
        self.selected_chosen = self
            .draft
            .get(pos)
            .or_else(|| pos.checked_sub(1).and_then(|i| self.draft.get(i)))
            .cloned();
        if self.inspected_id.as_deref() == Some(selected.as_str()) {
            self.inspected_id = self
                .selected_chosen
                .clone()
                .or_else(|| self.selected_source.clone());
        }
        cx.notify();
        true
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.saving = true;
        self.save_error = None;
        let library = self.library;
        let ids = self.draft.clone();
        let modal = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.set_monster_library(
                library,
                ids,
                move |outcome, _, cx| {
                    cx.defer(move |cx| {
                        let _ = modal.update(cx, |this, cx| {
                            this.saving = false;
                            match outcome {
                                EditOutcome::Applied => cx.emit(MonsterLibraryEvent::Close),
                                EditOutcome::Failed(err) => {
                                    this.save_error = Some(err);
                                    cx.notify();
                                }
                                EditOutcome::Dropped => {
                                    this.save_error = Some(
                                        "Build changed before the library could be saved."
                                            .to_owned(),
                                    );
                                    cx.notify();
                                }
                            }
                        });
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    fn find_monster(&self, id: &str) -> Option<&MonsterOption> {
        self.catalog
            .as_ref()?
            .monsters
            .iter()
            .find(|monster| monster.id == id)
    }
}

impl Render for MonsterLibraryModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (title, note) = title_and_note(self.library);

        let visible: Vec<&MonsterOption> = self.catalog.as_ref().map_or_else(Vec::new, |cat| {
            filter_monsters(
                &cat.monsters,
                &self.filter,
                self.game,
                self.library,
                cat.es_ratio,
            )
        });
        let chosen_monsters: Vec<(String, Option<&MonsterOption>)> = self
            .draft
            .iter()
            .map(|id| (id.clone(), self.find_monster(id)))
            .collect();
        let inspected = self
            .inspected_id
            .as_deref()
            .and_then(|id| self.find_monster(id));

        let close_entity = cx.entity().downgrade();
        let cancel_entity = cx.entity().downgrade();
        let save_entity = cx.entity().downgrade();

        Modal::new("monster-library-modal", title)
            .w(px(860.))
            .max_w(px(920.))
            .on_close(move |_, cx| {
                let _ = close_entity.update(cx, |_, cx| cx.emit(MonsterLibraryEvent::Close));
            })
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        render_chosen_column(self, &chosen_monsters, self.game, cx)
                            .w(px(230.))
                            .flex_none(),
                    )
                    .child(render_available_column(self, &visible, self.game, cx).flex_1())
                    .child(
                        render_stats_panel(
                            inspected,
                            self.game,
                            self.catalog.as_ref(),
                            self.gem_level,
                            &self.gem_level_input,
                            cx,
                        )
                        .w(px(270.))
                        .flex_none(),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(note),
            )
            .when_some(self.save_error.as_ref(), |modal, err| {
                modal.child(
                    div()
                        .text_size(theme.text.small)
                        .text_color(colors::danger())
                        .child(err.clone()),
                )
            })
            .footer(
                div()
                    .debug_selector(|| "monster-library-save-btn".to_owned())
                    .child(
                        Button::new("monster-library-save", "Save")
                            .primary()
                            .disabled(self.saving)
                            .on_click(move |_, _, cx| {
                                let _ = save_entity.update(cx, Self::save);
                            }),
                    ),
            )
            .footer(
                Button::new("monster-library-cancel", "Cancel").on_click(move |_, _, cx| {
                    let _ = cancel_entity.update(cx, |_, cx| cx.emit(MonsterLibraryEvent::Close));
                }),
            )
    }
}

/// The title of the dialog and the note under its columns.
const fn title_and_note(library: MonsterLibrary) -> (&'static str, &'static str) {
    match library {
        MonsterLibrary::Specters => (
            "Spectre Library",
            "Spectres in your Library must be assigned to an active Raise Spectre gem for their \
             buffs and curses to activate",
        ),
        MonsterLibrary::Beasts => (
            "Beast Library",
            "Beasts in your Library must be assigned to an active Companion gem for their buffs \
             and curses to activate",
        ),
    }
}

fn read_initial_library(
    session: &Entity<SessionController>,
    library: MonsterLibrary,
    cx: &gpui::App,
) -> (Game, Vec<String>) {
    let session_ref = session.read(cx);
    let game = session_ref.active_game();
    let ids = session_ref
        .build()
        .map_or_else(Vec::new, |build| match library {
            MonsterLibrary::Specters => build.specters.clone(),
            MonsterLibrary::Beasts => build.beast_companions.clone(),
        });
    (game, ids)
}

fn build_library_controls(
    game: Game,
    window: &mut Window,
    cx: &mut Context<MonsterLibraryModal>,
) -> (
    Entity<Select>,
    Entity<TextInput>,
    Entity<Select>,
    Entity<TextInput>,
) {
    let sort_entries: Vec<SelectEntry> = monster_sort_options(game)
        .into_iter()
        .map(|(_, label)| SelectEntry::option(label))
        .collect();
    let sort_select = cx.new(|cx| {
        Select::new("monster-sort", sort_entries, cx)
            .selected(Some(0))
            .aria_label("Sort monsters")
            .compact()
    });
    let search_input = cx.new(|cx| TextInput::search(window, cx).compact());
    let mode_entries: Vec<SelectEntry> = MonsterSearchMode::ALL
        .iter()
        .map(|&(_, label)| SelectEntry::option(label))
        .collect();
    let search_mode_select = cx.new(|cx| {
        Select::new("monster-search-mode", mode_entries, cx)
            .selected(Some(0))
            .aria_label("Search mode")
            .compact()
    });
    let gem_level_input = cx.new(|cx| {
        let mut input = TextInput::new(window, cx).compact();
        input.set_text(DEFAULT_MONSTER_GEM_LEVEL.to_string(), cx);
        input
    });
    (
        sort_select,
        search_input,
        search_mode_select,
        gem_level_input,
    )
}

fn subscribe_library_controls(
    sort_select: &Entity<Select>,
    search_input: &Entity<TextInput>,
    search_mode_select: &Entity<Select>,
    gem_level_input: &Entity<TextInput>,
    cx: &mut Context<MonsterLibraryModal>,
) -> Vec<Subscription> {
    vec![
        cx.subscribe(sort_select, |this, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(idx) = *event
                && let Some(&(mode, _)) = monster_sort_options(this.game).get(idx)
            {
                this.filter.sort_mode = mode;
                cx.notify();
            }
        }),
        cx.subscribe(search_input, |this, input, event: &TextInputEvent, cx| {
            if *event == TextInputEvent::Change {
                this.filter.query = input.read(cx).text().to_string();
                cx.notify();
            }
        }),
        cx.subscribe(search_mode_select, |this, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(idx) = *event
                && let Some(&(mode, _)) = MonsterSearchMode::ALL.get(idx)
            {
                this.filter.search_mode = mode;
                cx.notify();
            }
        }),
        cx.subscribe(
            gem_level_input,
            |this, input, event: &TextInputEvent, cx| {
                if *event == TextInputEvent::Change {
                    let raw = input.read(cx).text().to_string();
                    let digits: String = raw.chars().filter(char::is_ascii_digit).take(3).collect();
                    if digits != raw {
                        let cleaned = digits.clone();
                        input.update(cx, |field, cx| field.set_text(cleaned, cx));
                    }
                    this.gem_level = digits.parse::<u32>().unwrap_or(1).max(1);
                    cx.notify();
                }
            },
        ),
    ]
}
