//! Builds home page: full-pane saved builds browser, search, sort, game filter, drag-and-drop,
//! clipboard moves, inline action forms, XML file import/export, Import box, and user folder
//! controls.

mod actions;
mod controls;
pub mod rules;
#[cfg(test)]
mod rules_tests;
mod toolbar;
mod user_folder;
mod xml_files;

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, SharedString, Styled, Subscription, Task, Window, div,
    prelude::*, px,
};
use pob_build::SavedBuildList;
use pob_session::settings::{BuildSort, UserFolder};
use rubigo::{Select, TextInput, Theme};

use crate::actions::{BUILDS_HOME_CONTEXT, in_text_control};
use crate::dialogs::form_helpers::ListHandles;
use crate::session::SessionController;
use crate::tabs::import::ImportRequest;
use crate::widgets::colors;
use crate::widgets::document_list::forms::PendingAction;
use crate::widgets::document_list::list::{
    DocumentDropCallback, DocumentListEdits, DocumentListHandlers, ListHeight,
    render_document_list, render_folder_path,
};
use crate::widgets::document_list::menu::DocumentListMenus;
use crate::widgets::document_list::rules::folder_of;
use crate::widgets::document_list::{
    ClipboardMode, DocumentRow, EntryId, EntryKind, ListBanner, ListClipboard, render_banner,
};
use crate::widgets::import_code::ImportCodeBox;
use controls::Controls;
use rules::{BUILDS_LIST_LABELS, BuildQuery, BuildRowEntry, visible_rows};

/// Width of the right-hand Import and user-folder column.
const RIGHT_COLUMN_WIDTH_PX: f32 = 330.;

/// Events emitted by [`BuildsHome`] to the desktop shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildsHomeEvent {
    /// User clicked Back, pressed Escape, or finished loading a build.
    Back,
    /// User clicked `New build` or pressed `Ctrl/Cmd+N` (home closes first).
    NewBuild,
    /// User opened a saved build while the active build has unsaved changes.
    GuardedLoad(String),
    /// User picked an XML file to open while the active build has unsaved changes.
    GuardedOpenXml(PathBuf),
    /// User submitted a build code, XML, or link from the Import box (always imports as new).
    Import(ImportRequest),
}

/// The full-pane Builds home page.
pub struct BuildsHome {
    pub(super) session: Entity<SessionController>,
    pub(super) list: SavedBuildList,
    pub(super) list_from_mutation: bool,
    pub(super) query: BuildQuery,
    pub(super) selected: Option<EntryId>,
    pub(super) pending: Option<PendingAction>,
    pub(super) clipboard: Option<ListClipboard>,
    pub(super) banner: Option<ListBanner>,
    pub(super) busy: bool,
    pub(super) sort_select: Entity<Select>,
    pub(super) game_select: Entity<Select>,
    pub(super) search_input: Entity<TextInput>,
    pub(super) import_box: Entity<ImportCodeBox>,
    pub(super) list_handles: ListHandles,
    focus_handle: FocusHandle,
    /// The user folder whose builds the list shows.
    user_folder: UserFolder,
    load_task: Option<Task<()>>,
    pub(super) file_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<BuildsHomeEvent> for BuildsHome {}

impl Focusable for BuildsHome {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BuildsHome {
    /// Opens the Builds home page initialized to the active build's folder and selection.
    pub fn new(
        session: Entity<SessionController>,
        initial_banner: Option<ListBanner>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (active_name, game, sort, user_folder) = {
            let s = session.read(cx);
            (
                s.build().and_then(|b| b.session.active_build_name.clone()),
                s.active_game(),
                s.build_session().build_sort(),
                s.build_session().library().user_folder(),
            )
        };
        let initial_folder = active_name.as_deref().map_or_default(folder_of).to_owned();
        let initial_selected = active_name.as_ref().map(|path| EntryId {
            kind: EntryKind::Document,
            path: path.clone(),
        });

        let controls = Controls::new(&session, game, sort, window, cx);
        let load_task = spawn_initial_list(&session, cx);
        let focus_handle = cx.focus_handle();

        Self {
            session,
            banner: initial_banner,
            list: SavedBuildList::default(),
            list_from_mutation: false,
            query: BuildQuery {
                folder: initial_folder,
                search: String::new(),
                game: None,
                sort,
            },
            selected: initial_selected,
            pending: None,
            clipboard: None,
            busy: false,
            sort_select: controls.sort_select,
            game_select: controls.game_select,
            search_input: controls.search_input,
            import_box: controls.import_box,
            list_handles: ListHandles::new(cx),
            focus_handle,
            user_folder,
            load_task: Some(load_task),
            file_task: None,
            _subscriptions: controls.subscriptions,
        }
    }

    /// Lists the saved builds again, for example after another folder or an import.
    fn reload_list(&mut self, cx: &mut Context<Self>) {
        self.list_from_mutation = false;
        self.load_task = Some(spawn_initial_list(&self.session, cx));
    }

    /// Shows `banner` above the list, or clears it.
    pub fn set_banner(&mut self, banner: Option<ListBanner>, cx: &mut Context<Self>) {
        self.banner = banner;
        cx.notify();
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
    pub const fn selected(&self) -> Option<&EntryId> {
        self.selected.as_ref()
    }

    /// Active inline form label (`"New Folder"`, `"Rename Build"`, `"Confirm Delete"`, etc.).
    #[must_use]
    pub fn pending_label(&self) -> Option<String> {
        self.pending
            .as_ref()
            .map(|pending| pending.aria_label(BUILDS_LIST_LABELS))
    }

    /// Current status or error banner, if any.
    #[must_use]
    pub const fn banner(&self) -> Option<&ListBanner> {
        self.banner.as_ref()
    }

    /// Right-column build import box.
    #[must_use]
    pub const fn import_box(&self) -> &Entity<ImportCodeBox> {
        &self.import_box
    }

    /// Focus handle of the search input.
    #[must_use]
    pub fn search_focus_handle(&self, cx: &App) -> FocusHandle {
        self.search_input.focus_handle(cx)
    }

    /// Whether the internal list clipboard holds a copied or cut entry.
    #[must_use]
    pub const fn has_clipboard(&self) -> bool {
        self.clipboard.is_some()
    }

    /// Sets the search filter text.
    pub fn set_search(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        self.query.search = text.to_string();
        self.search_input
            .update(cx, |field, cx| field.set_text(text, cx));
        cx.notify();
    }

    /// Changes the sort order and remembers it for the next launch.
    pub fn set_sort(&mut self, sort: BuildSort, cx: &mut Context<Self>) {
        if let Some(ix) = BuildSort::ALL.iter().position(|&s| s == sort) {
            self.sort_select
                .update(cx, |s, cx| s.set_selected(Some(ix), cx));
        }
        self.apply_sort(sort, cx);
    }

    /// Selects a row and clears any pending inline form when selection changes.
    pub fn select_row(&mut self, row: EntryId, cx: &mut Context<Self>) {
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

    fn on_home_key_down(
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
            // As in upstream, Ctrl/Cmd+N starts a new build also from the text fields.
            "n" => {
                cx.stop_propagation();
                cx.emit(BuildsHomeEvent::NewBuild);
            }
            "v" if !in_text_control(window) && self.clipboard.is_some() => {
                cx.stop_propagation();
                self.paste_clipboard(window, cx);
            }
            // Only Cmd on macOS, where Ctrl+F moves the cursor in a text field.
            "f" if mods.secondary(cx) => {
                cx.stop_propagation();
                let search = self.search_input.focus_handle(cx);
                window.focus(&search, cx);
            }
            _ => {}
        }
    }

    fn build_list_handlers(cx: &Context<Self>) -> DocumentListHandlers {
        let sel_v = cx.entity().downgrade();
        let open_v = cx.entity().downgrade();
        let ren_v = cx.entity().downgrade();
        let del_v = cx.entity().downgrade();
        let copy_v = cx.entity().downgrade();
        let cut_v = cx.entity().downgrade();
        let drop_v = cx.entity().downgrade();

        let edits = DocumentListEdits {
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
        };
        let row_menu_v = cx.entity().downgrade();
        let empty_menu_v = cx.entity().downgrade();
        DocumentListHandlers {
            select: Rc::new(move |row, _, cx| {
                let _ = sel_v.update(cx, |this, cx| this.select_row(row, cx));
            }),
            open: Rc::new(move |row, _, cx| {
                let _ = open_v.update(cx, |this, cx| this.open_row(row, cx));
            }),
            edits: Some(edits),
            menus: Some(DocumentListMenus {
                row: Rc::new(move |row, _, cx| {
                    row_menu_v
                        .update(cx, |this, cx| this.row_menu(row, cx))
                        .unwrap_or_default()
                }),
                empty: Rc::new(move |_, cx| {
                    empty_menu_v
                        .update(cx, |this, cx| this.empty_menu(cx))
                        .unwrap_or_default()
                }),
            }),
        }
    }
}

fn spawn_initial_list(
    session: &Entity<SessionController>,
    cx: &mut Context<BuildsHome>,
) -> Task<()> {
    let query = session.read(cx).query_saved_builds(cx);
    cx.spawn(async move |this, cx| {
        let result = query.await;
        let _ = this.update(cx, |home, cx| {
            match result {
                Ok(first) if !home.list_from_mutation => home.list = first,
                Ok(_) => {}
                Err(err) => {
                    home.banner = Some(ListBanner {
                        is_error: true,
                        message: err.to_string(),
                    });
                }
            }
            cx.notify();
        });
    })
}

impl BuildsHome {
    fn render_list_column(&self, cx: &Context<Self>) -> gpui::Div {
        let rows: Vec<DocumentRow> = self
            .visible_rows()
            .iter()
            .map(BuildRowEntry::to_document_row)
            .collect();
        let cut_entry = self
            .clipboard
            .as_ref()
            .filter(|c| c.mode == ClipboardMode::Cut)
            .map(|c| &c.entry);

        let nav_v = cx.entity().downgrade();
        let drop_crumb_v = cx.entity().downgrade();
        let drop_on_crumb: DocumentDropCallback = Rc::new(move |row, target, window, cx| {
            let _ = drop_crumb_v.update(cx, |this, cx| {
                this.move_row_to_folder(row, &target, window, cx);
            });
        });
        let path_bar = render_folder_path(
            &self.query.folder,
            BUILDS_LIST_LABELS,
            move |folder, _, cx| {
                let _ = nav_v.update(cx, |this, cx| this.navigate_breadcrumb(folder, cx));
            },
            Some(&drop_on_crumb),
            cx,
        );

        let handlers = Self::build_list_handlers(cx);
        let build_list = render_document_list(
            &self.query.folder,
            &rows,
            self.selected.as_ref(),
            cut_entry,
            BUILDS_LIST_LABELS,
            ListHeight::Fill,
            &self.list_handles,
            &handlers,
            cx,
        );

        let mut left = div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .gap(px(8.))
            .p(px(16.))
            .child(self.render_toolbar(cx));

        if let Some(banner) = &self.banner {
            left = left.child(render_banner(banner, cx));
        }

        if let Some(pending) = &self.pending {
            let submit_v = cx.entity().downgrade();
            let cancel_v = cx.entity().downgrade();
            left = left.child(pending.render(
                BUILDS_LIST_LABELS,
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

        left.child(path_bar).child(build_list)
    }

    fn render_side_column(&self, cx: &Context<Self>) -> gpui::Div {
        let theme = Theme::get(cx);
        div()
            .w(px(RIGHT_COLUMN_WIDTH_PX))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(16.))
            .border_l_1()
            .border_color(colors::border())
            .bg(theme.colors.surface)
            .child(self.render_import_panel(cx))
            .child(self.render_user_folder(cx))
    }
}

impl Render for BuildsHome {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .id("builds-home")
            .key_context(BUILDS_HOME_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_home_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if window.focused(cx).is_none() {
                        window.focus(&this.focus_handle, cx);
                    }
                }),
            )
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .bg(theme.colors.background)
            .text_color(theme.colors.text)
            .child(self.render_header_row(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(self.render_list_column(cx))
                    .child(self.render_side_column(cx)),
            )
    }
}
