//! Inline action panels (New Folder, Rename, Copy, Delete) above a document list.

use gpui::{
    App, Context, Div, ElementId, Entity, FocusHandle, ParentElement, Styled, Subscription, Window,
    div, prelude::*, px,
};
use rubigo::{Button, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, Theme};

use super::rules::{
    NAME_SEPARATOR_HINT, folder_of, has_separator, join_path, name_of, target_folders,
};
use super::{DocumentListLabels, EntryId, EntryKind};
use crate::dialogs::form_helpers::{InputCallbacks, dialog_text_input, labeled_field};
use crate::widgets::colors;

/// Whether an entry form is renaming or copying a saved document/folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryMode {
    Rename,
    Copy,
}

/// Inline form active above a document list.
pub(crate) enum PendingAction {
    NewFolder {
        input: Entity<TextInput>,
        _sub: Subscription,
    },
    Entry {
        mode: EntryMode,
        entry: EntryId,
        input: Entity<TextInput>,
        folder_select: Entity<Select>,
        folders: Vec<String>,
        target_folder: String,
        _subs: Vec<Subscription>,
    },
    Delete {
        entry: EntryId,
        non_empty_folder: bool,
        cancel_focus: FocusHandle,
    },
}

impl PendingAction {
    pub(crate) fn new_folder<V: 'static>(
        callbacks: InputCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let (input, sub) = dialog_text_input(String::new(), None, true, callbacks, window, cx);
        Self::NewFolder { input, _sub: sub }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Entry form setup takes mode, entry, folder paths, labels, view accessor, callbacks, and window."
    )]
    pub(crate) fn entry<'a, V: 'static>(
        mode: EntryMode,
        entry: EntryId,
        all_folders: impl IntoIterator<Item = &'a str>,
        labels: DocumentListLabels,
        access: fn(&mut V) -> Option<&mut Self>,
        callbacks: InputCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let initial_name = name_of(&entry.path).to_owned();
        let initial_folder = folder_of(&entry.path).to_owned();
        let (input, input_sub) = dialog_text_input(initial_name, None, true, callbacks, window, cx);

        let mut folders = vec![String::new()];
        folders.extend(target_folders(all_folders, &entry));
        let entries: Vec<SelectEntry> = folders
            .iter()
            .map(|path| {
                if path.is_empty() {
                    SelectEntry::option(labels.root_name)
                } else {
                    SelectEntry::option(path.clone())
                }
            })
            .collect();
        let selected_ix = folders
            .iter()
            .position(|p| p == &initial_folder)
            .unwrap_or(0);
        let select_id = ElementId::Name(format!("{}-entry-folder", labels.id_prefix).into());
        let folder_select = cx.new(|cx| {
            Select::new(select_id, entries, cx)
                .aria_label("Folder")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(Some(selected_ix))
        });

        let folder_sub = cx.subscribe(&folder_select, move |view, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(index) = *event
                && let Some(Self::Entry {
                    folders,
                    target_folder,
                    ..
                }) = access(view)
                && let Some(next) = folders.get(index)
            {
                target_folder.clone_from(next);
                cx.notify();
            }
        });

        Self::Entry {
            mode,
            entry,
            input,
            folder_select,
            folders,
            target_folder: initial_folder,
            _subs: vec![input_sub, folder_sub],
        }
    }

    pub(crate) fn delete<V: 'static>(
        entry: EntryId,
        non_empty_folder: bool,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let cancel_focus = cx.focus_handle().tab_stop(true);
        window.focus(&cancel_focus, cx);
        Self::Delete {
            entry,
            non_empty_folder,
            cancel_focus,
        }
    }

    #[must_use]
    pub(crate) fn aria_label(&self, labels: DocumentListLabels) -> String {
        match self {
            Self::NewFolder { .. } => "New Folder".to_owned(),
            Self::Entry { mode, entry, .. } => match (mode, entry.kind) {
                (EntryMode::Rename, EntryKind::Document) => {
                    format!("Rename {}", labels.noun_title)
                }
                (EntryMode::Rename, EntryKind::Folder) => "Rename Folder".to_owned(),
                (EntryMode::Copy, EntryKind::Document) => format!("Copy {}", labels.noun_title),
                (EntryMode::Copy, EntryKind::Folder) => "Copy Folder".to_owned(),
            },
            Self::Delete { entry, .. } => match entry.kind {
                EntryKind::Document => "Confirm Delete".to_owned(),
                EntryKind::Folder => "Confirm Folder Delete".to_owned(),
            },
        }
    }

    pub(crate) fn set_input_text(&self, text: &str, cx: &mut App) {
        match self {
            Self::NewFolder { input, .. } | Self::Entry { input, .. } => {
                input.update(cx, |field, cx| field.set_text(text.to_owned(), cx));
            }
            Self::Delete { .. } => {}
        }
    }

    pub(crate) fn set_target_folder(&mut self, folder: &str, cx: &mut App) {
        if let Self::Entry {
            folders,
            target_folder,
            folder_select,
            ..
        } = self
            && let Some(ix) = folders.iter().position(|p| p == folder)
        {
            folder.clone_into(target_folder);
            folder_select.update(cx, |s, cx| s.set_selected(Some(ix), cx));
        }
    }

    /// Renders this inline form above the document list.
    pub(crate) fn render(
        &self,
        labels: DocumentListLabels,
        busy: bool,
        on_submit: impl Fn(&mut Window, &mut App) + 'static,
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
        cx: &App,
    ) -> Div {
        let theme = Theme::get(cx);
        let container = div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(8.))
            .p(px(8.))
            .border_1()
            .border_color(colors::border())
            .rounded(theme.border.panel_radius)
            .bg(theme.colors.surface);

        let actions = FormActions {
            busy,
            submit: Box::new(on_submit),
            cancel: Box::new(on_cancel),
        };
        match self {
            Self::NewFolder { input, .. } => {
                render_new_folder(container, labels, input, actions, cx)
            }
            Self::Entry {
                entry,
                input,
                folder_select,
                target_folder,
                ..
            } => render_entry(
                container,
                labels,
                entry,
                input,
                folder_select,
                target_folder,
                actions,
                cx,
            ),
            Self::Delete {
                entry,
                non_empty_folder,
                cancel_focus,
            } => render_delete(
                container,
                labels,
                entry,
                *non_empty_folder,
                cancel_focus,
                actions,
                cx,
            ),
        }
    }
}

type FormCallback = Box<dyn Fn(&mut Window, &mut App)>;

struct FormActions {
    busy: bool,
    submit: FormCallback,
    cancel: FormCallback,
}

struct SubmitCancelSpec {
    submit_id: ElementId,
    submit_label: &'static str,
    cancel_id: ElementId,
    disabled: bool,
    bad_sep: bool,
}

fn read_name_state(input: &Entity<TextInput>, cx: &App) -> (String, bool) {
    let trimmed = input.read(cx).text().trim().to_owned();
    let bad_sep = has_separator(&trimmed);
    (trimmed, bad_sep)
}

fn append_submit_cancel(
    container: Div,
    spec: SubmitCancelSpec,
    actions: FormActions,
    cx: &App,
) -> Div {
    let submit = actions.submit;
    let cancel = actions.cancel;
    container
        .child(
            Button::new(spec.submit_id, spec.submit_label)
                .compact()
                .disabled(spec.disabled)
                .on_click(move |_, window, cx| submit(window, cx)),
        )
        .child(
            Button::new(spec.cancel_id, "Cancel")
                .compact()
                .on_click(move |_, window, cx| cancel(window, cx)),
        )
        .when(spec.bad_sep, |el| el.child(render_name_hint(cx)))
}

fn render_new_folder(
    container: Div,
    labels: DocumentListLabels,
    input: &Entity<TextInput>,
    actions: FormActions,
    cx: &App,
) -> Div {
    let (trimmed, bad_sep) = read_name_state(input, cx);
    let disabled = actions.busy || trimmed.is_empty() || bad_sep;
    let prefix = labels.id_prefix;
    let body = container.child(
        labeled_field("Enter folder name:", input.clone(), cx)
            .flex_1()
            .min_w(px(180.)),
    );
    append_submit_cancel(
        body,
        SubmitCancelSpec {
            submit_id: ElementId::Name(format!("{prefix}-new-folder-create").into()),
            submit_label: "Create",
            cancel_id: ElementId::Name(format!("{prefix}-new-folder-cancel").into()),
            disabled,
            bad_sep,
        },
        actions,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Entry form rendering takes container, labels, entry, name input, folder select, target folder, and callbacks."
)]
fn render_entry(
    container: Div,
    labels: DocumentListLabels,
    entry: &EntryId,
    input: &Entity<TextInput>,
    folder_select: &Entity<Select>,
    target_folder: &str,
    actions: FormActions,
    cx: &App,
) -> Div {
    let (trimmed, bad_sep) = read_name_state(input, cx);
    let unchanged = join_path(target_folder, &trimmed) == entry.path;
    let disabled = actions.busy || trimmed.is_empty() || bad_sep || unchanged;
    let prompt_label = match entry.kind {
        EntryKind::Document => format!("Enter the new name for this {}:", labels.noun_singular),
        EntryKind::Folder => "Enter the new name for this folder:".to_owned(),
    };
    let prefix = labels.id_prefix;

    let body = container
        .child(
            labeled_field(prompt_label, input.clone(), cx)
                .flex_1()
                .min_w(px(180.)),
        )
        .child(labeled_field("Folder", folder_select.clone(), cx).w(px(170.)));
    append_submit_cancel(
        body,
        SubmitCancelSpec {
            submit_id: ElementId::Name(format!("{prefix}-entry-save").into()),
            submit_label: "Save",
            cancel_id: ElementId::Name(format!("{prefix}-entry-cancel").into()),
            disabled,
            bad_sep,
        },
        actions,
        cx,
    )
}

fn render_delete(
    container: Div,
    labels: DocumentListLabels,
    entry: &EntryId,
    non_empty_folder: bool,
    cancel_focus: &FocusHandle,
    actions: FormActions,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let name = name_of(&entry.path);
    let lines = if non_empty_folder {
        vec![
            "The folder is not empty.".to_owned(),
            "Are you sure you want to delete folder:".to_owned(),
            name.to_owned(),
            "This cannot be undone.".to_owned(),
        ]
    } else {
        vec![
            format!("Are you sure you want to delete {}:", labels.noun_singular),
            name.to_owned(),
            "This cannot be undone.".to_owned(),
        ]
    };
    let submit = actions.submit;
    let cancel = actions.cancel;
    let prefix = labels.id_prefix;

    container
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.))
                .text_size(theme.text.compact)
                .children(lines.into_iter().map(|line| div().child(line))),
        )
        .child(
            Button::new(
                ElementId::Name(format!("{prefix}-delete-confirm").into()),
                "Delete",
            )
            .compact()
            .disabled(actions.busy)
            .on_click(move |_, window, cx| submit(window, cx)),
        )
        .child(
            div()
                .id(ElementId::Name(
                    format!("{prefix}-delete-cancel-wrap").into(),
                ))
                .track_focus(cancel_focus)
                .child(
                    Button::new(
                        ElementId::Name(format!("{prefix}-delete-cancel").into()),
                        "Cancel",
                    )
                    .compact()
                    .on_click(move |_, window, cx| cancel(window, cx)),
                ),
        )
}

/// Renders the `/` validation note beneath name inputs.
pub(crate) fn render_name_hint(cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .w_full()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .child(NAME_SEPARATOR_HINT)
}
