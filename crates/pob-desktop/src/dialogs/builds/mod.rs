//! `Saved builds` dialog with folders, search, sorting, drag-and-drop, clipboard moves, inline
//! action forms, save form, and native XML open/save prompts.

mod actions;
mod forms;
mod list;
pub mod rules;
#[cfg(test)]
mod rules_tests;
mod toolbar;
mod xml_files;

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, Styled, Subscription, Task,
    Window, div, px,
};
use pob_app::{SavedBuildList, SavedKind};
use pob_core::Game;
use rubigo::{
    Modal, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent, Theme,
};

use crate::widgets::colors;
use crate::workbench::WorkbenchStore;
use forms::PendingAction;
use list::{BuildListHandlers, render_build_list, render_folder_path};
use rules::{
    BuildQuery, BuildRowEntry, BuildSort, SelectedRow, folder_of, join_path, name_of,
    search_placeholder, visible_rows,
};

/// Banner shown inside [`BuildsModal`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogBanner {
    /// `true` for red error border/text, `false` for green info status.
    pub is_error: bool,
    /// Banner message.
    pub message: String,
}

/// Configuration options when opening [`BuildsModal`].
#[derive(Debug, Clone, Default)]
pub struct BuildsModalOptions {
    /// Whether the `New` toolbar button and `Ctrl/Cmd+N` shortcut are enabled.
    pub allow_new_build: bool,
    /// Whether the `Open XML file…` / `Save XML file…` row is rendered.
    pub show_xml_files: bool,
    /// Optional initial status or error banner (e.g. after guarded XML import).
    pub initial_banner: Option<DialogBanner>,
}

/// Events emitted by [`BuildsModal`] to the desktop shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildsModalEvent {
    /// User closed the dialog without completing a guarded save.
    Close,
    /// User clicked `New` or pressed `Ctrl/Cmd+N` (dialog closes first).
    NewBuild,
    /// User opened a saved build while the active build has unsaved changes.
    GuardedLoad(String),
    /// User picked an XML file to open while the active build has unsaved changes.
    GuardedOpenXml(PathBuf),
    /// Active build was saved via the bottom save form.
    Saved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClipboardMode {
    Copy,
    Cut,
}

#[derive(Debug, Clone)]
pub(super) struct BuildClipboard {
    pub(super) mode: ClipboardMode,
    pub(super) row: SelectedRow,
}

/// The `Saved builds` modal dialog.
pub struct BuildsModal {
    pub(super) store: Entity<WorkbenchStore>,
    pub(super) options: BuildsModalOptions,
    pub(super) list: SavedBuildList,
    pub(super) list_from_mutation: bool,
    pub(super) query: BuildQuery,
    pub(super) selected: Option<SelectedRow>,
    pub(super) pending: Option<PendingAction>,
    pub(super) clipboard: Option<BuildClipboard>,
    pub(super) banner: Option<DialogBanner>,
    pub(super) busy: bool,
    pub(super) sort_select: Entity<Select>,
    pub(super) search_input: Entity<TextInput>,
    pub(super) save_input: Entity<TextInput>,
    pub(super) list_focus: FocusHandle,
    _load_task: Option<Task<()>>,
    pub(super) file_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<BuildsModalEvent> for BuildsModal {}

impl BuildsModal {
    /// Opens `Saved builds` initialized to the active build's folder and selection.
    pub fn new(
        store: Entity<WorkbenchStore>,
        options: BuildsModalOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (active_name, game) = {
            let s = store.read(cx);
            (
                s.build().and_then(|b| b.session.active_build_name.clone()),
                s.active_game(),
            )
        };
        let initial_folder = active_name.as_deref().map_or_default(folder_of).to_owned();
        let initial_selected = active_name.as_ref().map(|path| SelectedRow {
            kind: SavedKind::Build,
            path: path.clone(),
        });
        let initial_save_name = active_name.as_deref().map_or_default(name_of).to_owned();

        let (sort_select, search_input, save_input, subscriptions) =
            init_controls(&store, game, initial_save_name, window, cx);
        let load_task = spawn_initial_list(&store, cx);

        Self {
            store,
            banner: options.initial_banner.clone(),
            options,
            list: SavedBuildList::default(),
            list_from_mutation: false,
            query: BuildQuery {
                folder: initial_folder,
                search: String::new(),
                sort: BuildSort::Name,
            },
            selected: initial_selected,
            pending: None,
            clipboard: None,
            busy: false,
            sort_select,
            search_input,
            save_input,
            list_focus: cx.focus_handle().tab_stop(true),
            _load_task: Some(load_task),
            file_task: None,
            _subscriptions: subscriptions,
        }
    }

    /// Currently visible rows after filtering and sorting.
    #[must_use]
    pub fn visible_rows(&self) -> Vec<BuildRowEntry> {
        visible_rows(&self.list, &self.query)
    }

    /// Currently open folder path (`""` at root).
    #[must_use]
    pub fn open_folder(&self) -> &str {
        &self.query.folder
    }

    /// Currently selected row, if any.
    #[must_use]
    pub const fn selected(&self) -> Option<&SelectedRow> {
        self.selected.as_ref()
    }

    /// Active inline form label (`"New Folder"`, `"Rename Build"`, `"Confirm Delete"`, etc.).
    #[must_use]
    pub fn pending_label(&self) -> Option<&'static str> {
        self.pending.as_ref().map(PendingAction::aria_label)
    }

    /// Current dialog banner, if any.
    #[must_use]
    pub const fn banner(&self) -> Option<&DialogBanner> {
        self.banner.as_ref()
    }

    /// Current text of the bottom `Build name` input.
    #[must_use]
    pub fn save_name(&self, cx: &App) -> String {
        self.save_input.read(cx).text().to_string()
    }

    /// Sets the bottom `Build name` input text.
    pub fn set_save_name(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.save_input
            .update(cx, |field, cx| field.set_text(text, cx));
        cx.notify();
    }

    /// Sets the search filter text.
    pub fn set_search(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.query.search = text.to_string();
        self.search_input
            .update(cx, |field, cx| field.set_text(text, cx));
        cx.notify();
    }

    /// Changes the sort order.
    pub fn set_sort(&mut self, sort: BuildSort, cx: &mut Context<Self>) {
        self.query.sort = sort;
        if let Some(ix) = BuildSort::ALL.iter().position(|&s| s == sort) {
            self.sort_select
                .update(cx, |s, cx| s.set_selected(Some(ix), cx));
        }
        cx.notify();
    }

    /// Selects a row and clears any pending inline form when selection changes.
    pub fn select_row(&mut self, row: SelectedRow, cx: &mut Context<Self>) {
        if self.selected.as_ref() != Some(&row) {
            self.selected = Some(row);
            self.pending = None;
            cx.notify();
        }
    }

    /// Navigates to `folder` via breadcrumb (clears selection, keeps search).
    pub fn navigate_breadcrumb(&mut self, folder: String, cx: &mut Context<Self>) {
        self.selected = None;
        self.pending = None;
        self.query.folder = folder;
        cx.notify();
    }

    /// Label of the bottom save submit button (`"Save"` or `"Save As"`).
    #[must_use]
    pub fn save_button_label(&self, cx: &App) -> &'static str {
        let active_name = self
            .store
            .read(cx)
            .build()
            .and_then(|b| b.session.active_build_name.clone());
        let raw = self.save_input.read(cx).text().to_string();
        let trimmed = raw.trim();
        let is_save_as = active_name.as_deref().is_some_and(|active| {
            !trimmed.is_empty() && join_path(&self.query.folder, trimmed) != active
        });
        if is_save_as { "Save As" } else { "Save" }
    }

    fn is_text_focused(&self, window: &Window, cx: &App) -> bool {
        if self
            .search_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
            || self.save_input.read(cx).focus_handle(cx).is_focused(window)
        {
            return true;
        }
        match &self.pending {
            Some(PendingAction::NewFolder { input, .. } | PendingAction::Entry { input, .. }) => {
                input.read(cx).focus_handle(cx).is_focused(window)
            }
            _ => false,
        }
    }

    fn on_dialog_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        let is_cmd = (mods.control || mods.platform) && !mods.alt && !mods.shift;
        if !is_cmd {
            return;
        }
        match event.keystroke.key.as_str() {
            "n" if self.options.allow_new_build => {
                cx.stop_propagation();
                cx.emit(BuildsModalEvent::NewBuild);
            }
            "v" if !self.is_text_focused(window, cx) => {
                cx.stop_propagation();
                self.paste_clipboard(window, cx);
            }
            _ => {}
        }
    }

    fn build_list_handlers(cx: &Context<Self>) -> BuildListHandlers {
        let sel_v = cx.entity().downgrade();
        let open_v = cx.entity().downgrade();
        let ren_v = cx.entity().downgrade();
        let del_v = cx.entity().downgrade();
        let copy_v = cx.entity().downgrade();
        let cut_v = cx.entity().downgrade();
        let drop_v = cx.entity().downgrade();

        BuildListHandlers {
            select: Rc::new(move |row, _, cx| {
                let _ = sel_v.update(cx, |this, cx| this.select_row(row, cx));
            }),
            open: Rc::new(move |row, _, cx| {
                let _ = open_v.update(cx, |this, cx| this.open_row(row, cx));
            }),
            rename: Rc::new(move |row, window, cx| {
                let _ = ren_v.update(cx, |this, cx| {
                    this.start_row_action(row, "rename", window, cx);
                });
            }),
            delete: Rc::new(move |row, window, cx| {
                let _ = del_v.update(cx, |this, cx| {
                    this.start_row_action(row, "delete", window, cx);
                });
            }),
            copy_clip: Rc::new(move |row, _, cx| {
                let _ = copy_v.update(cx, |this, cx| this.set_clipboard(false, row, cx));
            }),
            cut_clip: Rc::new(move |row, _, cx| {
                let _ = cut_v.update(cx, |this, cx| this.set_clipboard(true, row, cx));
            }),
            drop_to_folder: Rc::new(move |row, target, window, cx| {
                let _ = drop_v.update(cx, |this, cx| {
                    this.move_row_to_folder(row, &target, window, cx);
                });
            }),
        }
    }
}

fn init_controls(
    store: &Entity<WorkbenchStore>,
    game: Game,
    initial_save_name: String,
    window: &mut Window,
    cx: &mut Context<BuildsModal>,
) -> (
    Entity<Select>,
    Entity<TextInput>,
    Entity<TextInput>,
    Vec<Subscription>,
) {
    let sort_entries: Vec<SelectEntry> = BuildSort::ALL
        .into_iter()
        .map(|sort| SelectEntry::option(sort.label()))
        .collect();
    let sort_select = cx.new(|cx| {
        Select::new("builds-sort-select", sort_entries, cx)
            .aria_label("Sort builds")
            .placement(SelectPlacement::Below)
            .compact()
            .selected(Some(0))
    });
    let search_input = cx.new(|cx| {
        TextInput::new(window, cx)
            .placeholder(search_placeholder(game))
            .compact()
    });
    let save_input = cx.new(|cx| {
        let mut input = TextInput::new(window, cx).compact();
        input.set_text(initial_save_name, cx);
        input
    });

    let subscriptions = vec![
        cx.observe(store, |_, _, cx| cx.notify()),
        cx.subscribe(&sort_select, |this, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(ix) = *event
                && let Some(&sort) = BuildSort::ALL.get(ix)
            {
                this.query.sort = sort;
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
    (sort_select, search_input, save_input, subscriptions)
}

fn spawn_initial_list(store: &Entity<WorkbenchStore>, cx: &mut Context<BuildsModal>) -> Task<()> {
    let query = store
        .read(cx)
        .query(pob_workbench::Workbench::list_saved_builds, cx);
    cx.spawn(async move |this, cx| {
        let result = query.await;
        let _ = this.update(cx, |modal, cx| {
            match result {
                Ok(first) if !modal.list_from_mutation => modal.list = first,
                Ok(_) => {}
                Err(err) => {
                    modal.banner = Some(DialogBanner {
                        is_error: true,
                        message: err.to_string(),
                    });
                }
            }
            cx.notify();
        });
    })
}

impl Render for BuildsModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let rows = self.visible_rows();
        let cut_row = self
            .clipboard
            .as_ref()
            .filter(|c| c.mode == ClipboardMode::Cut)
            .map(|c| &c.row);

        let nav_v = cx.entity().downgrade();
        let drop_crumb_v = cx.entity().downgrade();
        let path_bar = render_folder_path(
            &self.query.folder,
            move |folder, _, cx| {
                let _ = nav_v.update(cx, |this, cx| this.navigate_breadcrumb(folder, cx));
            },
            move |row, target, window, cx| {
                let _ = drop_crumb_v.update(cx, |this, cx| {
                    this.move_row_to_folder(row, &target, window, cx);
                });
            },
            cx,
        );

        let handlers = Self::build_list_handlers(cx);
        let build_list = render_build_list(
            &self.query.folder,
            &rows,
            self.selected.as_ref(),
            cut_row,
            &self.list_focus,
            &handlers,
            cx,
        );

        let close_v = cx.entity().downgrade();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .on_key_down(cx.listener(Self::on_dialog_key_down))
            .child(self.render_toolbar(cx));

        if let Some(banner) = &self.banner {
            let color = if banner.is_error {
                theme.colors.danger
            } else {
                colors::ok()
            };
            body = body.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .border_1()
                    .border_color(color)
                    .text_size(theme.text.compact)
                    .text_color(color)
                    .child(banner.message.clone()),
            );
        }

        if let Some(pending) = &self.pending {
            let submit_v = cx.entity().downgrade();
            let cancel_v = cx.entity().downgrade();
            body = body.child(pending.render(
                self.busy,
                move |window, cx| {
                    let _ = submit_v.update(cx, |this, cx| this.submit_pending(window, cx));
                },
                move |window, cx| {
                    let _ = cancel_v.update(cx, |this, cx| this.cancel_pending(window, cx));
                },
                cx,
            ));
        }

        body = body
            .child(path_bar)
            .child(build_list)
            .child(self.render_save_form(cx));

        if self.options.show_xml_files {
            body = body.child(self.render_xml_buttons(cx));
        }

        Modal::new("saved-builds-modal", "Saved builds")
            .w(px(720.))
            .on_close(move |_, cx| {
                let _ = close_v.update(cx, |_, cx| cx.emit(BuildsModalEvent::Close));
            })
            .child(body)
    }
}
