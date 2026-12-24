//! Name and Custom Loadout sub-dialogs for `Manage Loadouts`.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Subscription,
    Window, px,
};
use pob_build::LoadoutEdit;
use pob_session::BuildView;
use pob_session::views::set_views::NamedLoadoutView;
use rubigo::{Button, Modal, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput};

use crate::dialogs::form_helpers::{InputCallbacks, clamped_name_input, labeled_field};
use crate::dialogs::sets::render_error_box;
use crate::widgets::sets::set_title;

/// Sub-dialog kind for naming or creating a custom loadout.
#[derive(Debug, Clone)]
pub(crate) enum NameDialogKind {
    New,
    Rename { loadout_name: String },
    Copy { source_name: String },
    Custom,
}

struct SetPicker {
    select: Entity<Select>,
    ids: Vec<u32>,
    selected: Option<u32>,
    _sub: Subscription,
}

impl SetPicker {
    fn new<V: 'static>(
        id: &'static str,
        aria_label: &'static str,
        items: Vec<(u32, String)>,
        initial: Option<u32>,
        slot: fn(&mut CustomPickers) -> &mut Self,
        access: fn(&mut V) -> Option<&mut LoadoutNameDialog>,
        cx: &mut Context<V>,
    ) -> Self {
        let ids: Vec<u32> = items.iter().map(|(id, _)| *id).collect();
        let selected = initial.filter(|id| ids.contains(id));
        let mut entries = Vec::with_capacity(items.len() + 1);
        entries.push(SelectEntry::option("New"));
        for (_, title) in items {
            entries.push(SelectEntry::option(title));
        }
        let sel_ix = selected_option(&ids, selected);
        let select = cx.new(|cx| {
            Select::new(id, entries, cx)
                .aria_label(aria_label)
                .placement(SelectPlacement::Below)
                .selected(Some(sel_ix))
        });
        let sub = cx.subscribe(&select, move |view, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(ix) = *event
                && let Some(dialog) = access(view)
                && let Some(custom) = &mut dialog.custom
            {
                let picker = slot(custom);
                picker.selected = ix.checked_sub(1).and_then(|i| picker.ids.get(i).copied());
                cx.notify();
            }
        });
        Self {
            select,
            ids,
            selected,
            _sub: sub,
        }
    }

    fn set_selected(&mut self, value: Option<u32>, cx: &mut App) {
        self.selected = value;
        let ix = selected_option(&self.ids, value);
        self.select.update(cx, |s, cx| s.set_selected(Some(ix), cx));
    }
}

struct CustomPickers {
    tree: SetPicker,
    skill: SetPicker,
    item: SetPicker,
    config: SetPicker,
}

/// Active state of a `New` / `Rename` / `Copy` / `Create Custom` loadout sub-dialog.
pub(crate) struct LoadoutNameDialog {
    kind: NameDialogKind,
    input: Entity<TextInput>,
    custom: Option<CustomPickers>,
    _subscription: Subscription,
}

impl LoadoutNameDialog {
    #[expect(
        clippy::too_many_arguments,
        reason = "Sub-dialog builder accepts kind, default name, optional source, build, accessor, and callbacks."
    )]
    pub(crate) fn new<V: 'static>(
        kind: NameDialogKind,
        default_name: String,
        source: Option<&NamedLoadoutView>,
        build: Option<&BuildView>,
        access: fn(&mut V) -> Option<&mut Self>,
        callbacks: InputCallbacks<V>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let (input, subscription) = clamped_name_input(default_name, callbacks, window, cx);
        let custom = matches!(kind, NameDialogKind::Custom)
            .then(|| CustomPickers::new(source, build, access, cx));
        Self {
            kind,
            input,
            custom,
            _subscription: subscription,
        }
    }

    pub(crate) const fn title(&self) -> &'static str {
        match self.kind {
            NameDialogKind::New => "New Loadout",
            NameDialogKind::Rename { .. } => "Rename Loadout",
            NameDialogKind::Copy { .. } => "Copy Loadout",
            NameDialogKind::Custom => "Create Custom Loadout",
        }
    }

    pub(crate) fn set_disabled(&self, disabled: bool, cx: &mut App) {
        self.input.update(cx, |f, cx| f.set_disabled(disabled, cx));
        if let Some(custom) = &self.custom {
            for select in [
                &custom.tree.select,
                &custom.skill.select,
                &custom.item.select,
                &custom.config.select,
            ] {
                select.update(cx, |s, cx| s.set_disabled(disabled, cx));
            }
        }
    }

    pub(crate) fn is_valid(&self, build: Option<&BuildView>, cx: &App) -> bool {
        let trimmed = self.input.read(cx).text().trim();
        if trimmed.is_empty() {
            return false;
        }
        let Some(build) = build else {
            return true;
        };
        let taken_spec = build.sets.tree_specs.iter().any(|s| s.title == trimmed);
        let taken_loadout = build.sets.loadouts.iter().any(|l| l.name == trimmed);
        !taken_spec && !taken_loadout
    }

    pub(crate) fn build_edit(&self, cx: &App) -> Option<LoadoutEdit> {
        let name = self.input.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return None;
        }
        Some(match &self.kind {
            NameDialogKind::New => LoadoutEdit::New { name },
            NameDialogKind::Rename { loadout_name } => LoadoutEdit::Rename {
                loadout_name: loadout_name.clone(),
                new_name: name,
            },
            NameDialogKind::Copy { source_name } => LoadoutEdit::Copy {
                source_name: source_name.clone(),
                new_name: name,
            },
            NameDialogKind::Custom => {
                let (tree_spec, skill_set, item_set, config_set) =
                    self.custom.as_ref().map_or((None, None, None, None), |c| {
                        (
                            c.tree.selected,
                            c.skill.selected,
                            c.item.selected,
                            c.config.selected,
                        )
                    });
                LoadoutEdit::Custom {
                    name,
                    tree_spec,
                    skill_set,
                    item_set,
                    config_set,
                }
            }
        })
    }

    pub(crate) const fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    pub(crate) fn set_custom_sources(
        &mut self,
        tree_spec: Option<u32>,
        skill_set: Option<u32>,
        item_set: Option<u32>,
        config_set: Option<u32>,
        cx: &mut App,
    ) {
        if let Some(custom) = &mut self.custom {
            custom.tree.set_selected(tree_spec, cx);
            custom.skill.set_selected(skill_set, cx);
            custom.item.set_selected(item_set, cx);
            custom.config.set_selected(config_set, cx);
        }
    }

    pub(crate) fn render(
        &self,
        build: Option<&BuildView>,
        busy: bool,
        error: Option<&str>,
        on_submit: impl Fn(&mut Window, &mut App) + 'static,
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
        cx: &App,
    ) -> AnyElement {
        let valid = self.is_valid(build, cx);
        let on_cancel = Rc::new(on_cancel);
        let close_cancel = Rc::clone(&on_cancel);

        let mut modal = Modal::new("loadout-name-modal", self.title())
            .w(px(480.))
            .on_close(move |window, cx| close_cancel(window, cx))
            .child(labeled_field(
                "Enter name for this loadout:",
                self.input.clone(),
                cx,
            ));

        if let Some(custom) = &self.custom {
            modal = modal
                .child(labeled_field(
                    "Copy from Tree:",
                    custom.tree.select.clone(),
                    cx,
                ))
                .child(labeled_field(
                    "Copy from Skill Set:",
                    custom.skill.select.clone(),
                    cx,
                ))
                .child(labeled_field(
                    "Copy from Item Set:",
                    custom.item.select.clone(),
                    cx,
                ))
                .child(labeled_field(
                    "Copy from Config Set:",
                    custom.config.select.clone(),
                    cx,
                ));
        }

        if let Some(err) = error {
            modal = modal.child(render_error_box(err, cx));
        }

        modal
            .footer(
                Button::new("loadout-name-save", "Save")
                    .primary()
                    .disabled(busy || !valid)
                    .on_click(move |_, window, cx| on_submit(window, cx)),
            )
            .footer(
                Button::new("loadout-name-cancel", "Cancel")
                    .disabled(busy)
                    .on_click(move |_, window, cx| on_cancel(window, cx)),
            )
            .into_any_element()
    }
}

impl CustomPickers {
    fn new<V: 'static>(
        source: Option<&NamedLoadoutView>,
        build: Option<&BuildView>,
        access: fn(&mut V) -> Option<&mut LoadoutNameDialog>,
        cx: &mut Context<V>,
    ) -> Self {
        let tree_items = build.map_or_else(Vec::new, |b| {
            b.sets
                .tree_specs
                .iter()
                .map(|s| (s.id, set_title(&s.title).to_owned()))
                .collect()
        });
        let skill_items = build.map_or_else(Vec::new, |b| {
            b.sets
                .skill_sets
                .iter()
                .map(|s| (s.id, set_title(&s.title).to_owned()))
                .collect()
        });
        let item_items = build.map_or_else(Vec::new, |b| {
            b.sets
                .item_sets
                .iter()
                .map(|s| (s.id, set_title(&s.title).to_owned()))
                .collect()
        });
        let config_items = build.map_or_else(Vec::new, |b| {
            b.sets
                .config_sets
                .iter()
                .map(|s| (s.id, set_title(&s.title).to_owned()))
                .collect()
        });

        Self {
            tree: SetPicker::new(
                "custom-loadout-tree",
                "Copy from Tree:",
                tree_items,
                source.map(|l| l.tree_spec),
                |c| &mut c.tree,
                access,
                cx,
            ),
            skill: SetPicker::new(
                "custom-loadout-skill",
                "Copy from Skill Set:",
                skill_items,
                source.map(|l| l.skill_set),
                |c| &mut c.skill,
                access,
                cx,
            ),
            item: SetPicker::new(
                "custom-loadout-item",
                "Copy from Item Set:",
                item_items,
                source.map(|l| l.item_set),
                |c| &mut c.item,
                access,
                cx,
            ),
            config: SetPicker::new(
                "custom-loadout-config",
                "Copy from Config Set:",
                config_items,
                source.map(|l| l.config_set),
                |c| &mut c.config,
                access,
                cx,
            ),
        }
    }
}

fn selected_option(ids: &[u32], id: Option<u32>) -> usize {
    id.and_then(|target| ids.iter().position(|&item| item == target))
        .map_or(0, |ix| ix + 1)
}
