//! Reusable build set selector bar (`<label> <dropdown> Manage...`) with its manager modal.
//!
//! Later tabs embed [`BuildSetSelector`] directly for config sets, skill sets, item sets (with
//! equipped-item hover tooltips), and passive tree specs. The tab mounts
//! [`BuildSetSelector::render_dialog`] in the shell modal layer and counts
//! [`BuildSetSelector::is_manager_open`] as an open modal.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use pob_app::SetKind;
use rubigo::{Button, Select, SelectEntry, SelectEvent, SelectPlacement, Theme};

use super::item_tooltip::render_item_set_tooltip;
use super::set_title;
use crate::dialogs::sets::{
    ItemSetManagerModal, SetManagerEvent, SetManagerModal, TreeSpecManagerModal,
};
use crate::tabs::tree::toolbar::spec_select::spec_list_text;
use crate::workbench::WorkbenchStore;

enum ActiveManager {
    Standard {
        modal: Entity<SetManagerModal>,
        _sub: Subscription,
    },
    ItemSets {
        modal: Entity<ItemSetManagerModal>,
        _sub: Subscription,
    },
    TreeSpecs {
        modal: Entity<TreeSpecManagerModal>,
        _sub: Subscription,
    },
}

/// Reusable set selector bar (`[Label] [Dropdown] [Manage...]`) bound to [`WorkbenchStore`].
pub struct BuildSetSelector {
    store: Entity<WorkbenchStore>,
    kind: SetKind,
    label: SharedString,
    select: Entity<Select>,
    set_ids: Rc<RefCell<Vec<u32>>>,
    last_labels: Vec<String>,
    manager: Option<ActiveManager>,
    _subscriptions: Vec<Subscription>,
}

impl BuildSetSelector {
    /// Creates a reusable set selector for `kind` with display `label`.
    pub fn new(
        store: Entity<WorkbenchStore>,
        kind: SetKind,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = label.into();
        let set_ids: Rc<RefCell<Vec<u32>>> = Rc::new(RefCell::new(Vec::new()));
        let aria_label = if label.is_empty() {
            SharedString::from(default_aria_label(kind))
        } else {
            label.clone()
        };
        let select_id = SharedString::from(format!("set-selector-{}", kind_slug(kind)));

        let tip_ids = Rc::clone(&set_ids);
        let tip_store = store.clone();
        let select = cx.new(|cx| {
            let mut control = Select::new(select_id, Vec::new(), cx)
                .aria_label(aria_label)
                .placement(SelectPlacement::Below)
                .compact();
            if kind == SetKind::ItemSet {
                control = control
                    .closed_tooltip(false)
                    .option_tooltip(move |index, _, cx| {
                        let set_id = *tip_ids.borrow().get(index)?;
                        let build = tip_store.read(cx).build()?;
                        render_item_set_tooltip(build, set_id, cx)
                    });
            }
            control
        });

        let subscriptions = vec![
            cx.observe(&store, |this, _, cx| this.sync(cx)),
            cx.subscribe(&select, |this, _, event: &SelectEvent, cx| {
                this.on_select_event(*event, cx);
            }),
        ];

        let mut selector = Self {
            store,
            kind,
            label,
            select,
            set_ids,
            last_labels: Vec::new(),
            manager: None,
            _subscriptions: subscriptions,
        };
        selector.sync(cx);
        selector
    }

    /// Creates a selector for `Config set:`.
    pub fn config_set(store: Entity<WorkbenchStore>, cx: &mut Context<Self>) -> Self {
        Self::new(store, SetKind::ConfigSet, "Config set:", cx)
    }

    /// Creates a selector for `Skill set:`.
    pub fn skill_set(store: Entity<WorkbenchStore>, cx: &mut Context<Self>) -> Self {
        Self::new(store, SetKind::SkillSet, "Skill set:", cx)
    }

    /// Creates a selector for `Item set:` with equipped-item hover tooltips and shared sets.
    pub fn item_set(store: Entity<WorkbenchStore>, cx: &mut Context<Self>) -> Self {
        Self::new(store, SetKind::ItemSet, "Item set:", cx)
    }

    /// Creates a selector for `Passive tree:` (used alongside passive tree jewel slots).
    pub fn passive_tree(store: Entity<WorkbenchStore>, cx: &mut Context<Self>) -> Self {
        Self::new(store, SetKind::TreeSpec, "Passive tree:", cx)
    }

    /// Underlying [`Select`] entity.
    #[must_use]
    pub const fn select(&self) -> &Entity<Select> {
        &self.select
    }

    /// Whether this selector's manager modal is currently open.
    #[must_use]
    pub const fn is_manager_open(&self) -> bool {
        self.manager.is_some()
    }

    /// Opens the manager modal for this set kind.
    pub fn open_manager(&mut self, cx: &mut Context<Self>) {
        let store = self.store.clone();
        self.manager = Some(match self.kind {
            SetKind::ConfigSet | SetKind::SkillSet => {
                let kind = self.kind;
                let modal = cx.new(|cx| SetManagerModal::new(store, kind, cx));
                let sub = cx.subscribe(&modal, |this, _, _: &SetManagerEvent, cx| {
                    this.close_manager(cx);
                });
                ActiveManager::Standard { modal, _sub: sub }
            }
            SetKind::ItemSet => {
                let modal = cx.new(|cx| ItemSetManagerModal::new(store, cx));
                let sub = cx.subscribe(&modal, |this, _, _: &SetManagerEvent, cx| {
                    this.close_manager(cx);
                });
                ActiveManager::ItemSets { modal, _sub: sub }
            }
            SetKind::TreeSpec => {
                let modal = cx.new(|cx| TreeSpecManagerModal::new(store, true, cx));
                let sub = cx.subscribe(&modal, |this, _, _: &SetManagerEvent, cx| {
                    this.close_manager(cx);
                });
                ActiveManager::TreeSpecs { modal, _sub: sub }
            }
        });
        cx.notify();
    }

    /// Closes the manager modal if open.
    pub fn close_manager(&mut self, cx: &mut Context<Self>) {
        if self.manager.take().is_some() {
            cx.notify();
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (ids, labels, active) = self.read_sets(cx);
        let disabled = ids.len() <= 1;
        let selected = ids.iter().position(|&id| id == active);
        *self.set_ids.borrow_mut() = ids;
        if self.last_labels != labels {
            let entries = labels.iter().cloned().map(SelectEntry::option).collect();
            self.select.update(cx, |s, cx| s.set_entries(entries, cx));
            self.last_labels = labels;
        }
        self.select.update(cx, |s, cx| {
            s.set_selected(selected, cx);
            s.set_disabled(disabled, cx);
        });
        cx.notify();
    }

    fn read_sets(&self, cx: &App) -> (Vec<u32>, Vec<String>, u32) {
        let Some(build) = self.store.read(cx).build() else {
            return (Vec::new(), Vec::new(), 0);
        };
        match self.kind {
            SetKind::TreeSpec => (
                build.sets.tree_specs.iter().map(|s| s.id).collect(),
                build.sets.tree_specs.iter().map(spec_list_text).collect(),
                build.sets.active_spec,
            ),
            SetKind::ItemSet => (
                build.sets.item_sets.iter().map(|s| s.id).collect(),
                build
                    .sets
                    .item_sets
                    .iter()
                    .map(|s| set_title(&s.title).to_owned())
                    .collect(),
                build.sets.active_item_set,
            ),
            SetKind::SkillSet => (
                build.sets.skill_sets.iter().map(|s| s.id).collect(),
                build
                    .sets
                    .skill_sets
                    .iter()
                    .map(|s| set_title(&s.title).to_owned())
                    .collect(),
                build.sets.active_skill_set,
            ),
            SetKind::ConfigSet => (
                build.sets.config_sets.iter().map(|s| s.id).collect(),
                build
                    .sets
                    .config_sets
                    .iter()
                    .map(|s| set_title(&s.title).to_owned())
                    .collect(),
                build.sets.active_config_set,
            ),
        }
    }

    fn on_select_event(&mut self, event: SelectEvent, cx: &mut Context<Self>) {
        let SelectEvent::Change(index) = event else {
            return;
        };
        let Some(set_id) = self.set_ids.borrow().get(index).copied() else {
            return;
        };
        let (_, _, active) = self.read_sets(cx);
        if active != set_id {
            let kind = self.kind;
            self.store
                .update(cx, |store, cx| store.select_set(kind, set_id, cx));
        }
    }

    /// The open manager dialog, for the shell modal layer.
    #[must_use]
    pub fn render_dialog(&self) -> Option<AnyElement> {
        self.manager.as_ref().map(|manager| match manager {
            ActiveManager::Standard { modal, .. } => modal.clone().into_any_element(),
            ActiveManager::ItemSets { modal, .. } => modal.clone().into_any_element(),
            ActiveManager::TreeSpecs { modal, .. } => modal.clone().into_any_element(),
        })
    }
}

impl Render for BuildSetSelector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.set_ids.borrow().is_empty() {
            return div().into_any_element();
        }
        let theme = Theme::get(cx);
        let manage_id = SharedString::from(format!("set-manage-{}", kind_slug(self.kind)));
        let entity = cx.entity().downgrade();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .when(!self.label.is_empty(), |row| {
                row.child(
                    div()
                        .text_size(theme.text.compact)
                        .text_color(theme.colors.text_muted)
                        .child(self.label.clone()),
                )
            })
            .child(div().min_w(px(140.)).child(self.select.clone()))
            .child(
                Button::new(manage_id, "Manage...")
                    .compact()
                    .text_size(theme.text.compact)
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, BuildSetSelector::open_manager);
                    }),
            )
            .into_any_element()
    }
}

const fn kind_slug(kind: SetKind) -> &'static str {
    match kind {
        SetKind::TreeSpec => "tree-spec",
        SetKind::ItemSet => "item-set",
        SetKind::SkillSet => "skill-set",
        SetKind::ConfigSet => "config-set",
    }
}

const fn default_aria_label(kind: SetKind) -> &'static str {
    match kind {
        SetKind::TreeSpec => "Passive tree:",
        SetKind::ItemSet => "Item set:",
        SetKind::SkillSet => "Skill set:",
        SetKind::ConfigSet => "Config set:",
    }
}
