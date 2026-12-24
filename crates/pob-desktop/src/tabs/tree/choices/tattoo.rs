//! `PoE` 1 tattoo and runegraft picker modal with legacy toggle, remembered choice, and
//! tattoo count tracking (`N/50`).

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement, RenderImage, SharedString, Styled,
    Subscription, div, prelude::*, px,
};
use pob_session::BuildView;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::tree::TattooView;
use rubigo::{Button, Checkbox, OptionIcon, Select, SelectEvent, SelectOption, Theme};
use rustc_hash::FxHashMap;

use super::{
    GenerationScoped, ModalContext, TargetSlot, cancel_modal_button, closeable_modal,
    populate_tooltip_select,
};
use crate::widgets::colors;
use rubigo::TextTooltip;

/// Maximum number of non-runegraft tattoos allowed on a tree before warning color.
pub(crate) const MAX_TATTOOS: usize = 50;

/// Filters and alphabetically sorts tattoos according to `show_legacy`.
#[must_use]
pub(crate) fn listed_tattoos(tattoos: &[TattooView], show_legacy: bool) -> Vec<TattooView> {
    let mut out: Vec<TattooView> = tattoos
        .iter()
        .filter(|t| show_legacy || !t.legacy)
        .cloned()
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Counts applied non-runegraft tattoos and builds the grouped tooltip text.
#[must_use]
pub(crate) fn tattoo_count_summary(build: &BuildView) -> (usize, String) {
    let applied: Vec<&[String]> = build
        .node_overrides
        .iter()
        .filter(|ov| !ov.runegraft)
        .map(|ov| ov.stats.as_slice())
        .collect();
    let count = applied.len();
    let mut grouped: BTreeMap<String, usize> = BTreeMap::new();
    for stats in applied {
        let key = stats
            .iter()
            .filter(|line| !line.contains("Limited") && !line.contains("Requires"))
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        if !key.is_empty() {
            *grouped.entry(key).or_insert(0) += 1;
        }
    }
    let lines: Vec<String> = grouped
        .into_iter()
        .map(|(line, n)| format!("({n}) {line}"))
        .collect();
    (count, lines.join("\n"))
}

/// Target node for the tattoo/runegraft picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TattooTarget {
    pub(crate) node_id: u32,
    pub(crate) group_key: String,
    pub(crate) replaced: bool,
    pub(crate) all_tattoos: Vec<TattooView>,
    /// The loaded icons of `all_tattoos`, by [`TattooView::icon`].
    pub(crate) icons: BTreeMap<String, Arc<RenderImage>>,
    pub(crate) generation: u64,
}

impl GenerationScoped for TattooTarget {
    fn generation(&self) -> u64 {
        self.generation
    }
}

/// State of the `Replace Modifier of Node` modal.
pub(crate) struct TattooPickerState {
    pub(crate) target: TargetSlot<TattooTarget>,
    visible: Vec<TattooView>,
    selected_name: Option<String>,
    show_legacy: bool,
    remembered: FxHashMap<String, String>,
    select: Entity<Select>,
    _subscription: Subscription,
}

impl TattooPickerState {
    /// Creates the tattoo picker state.
    pub(crate) fn new<V: 'static>(access: fn(&mut V) -> &mut Self, cx: &mut Context<V>) -> Self {
        let select =
            cx.new(|cx| Select::new("tattoo-picker-select", Vec::new(), cx).aria_label("Modifier"));
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let state = access(view);
                state.selected_name = state.visible.get(index).map(|t| t.name.clone());
                cx.notify();
            }
        });
        Self {
            target: TargetSlot::default(),
            visible: Vec::new(),
            selected_name: None,
            show_legacy: false,
            remembered: FxHashMap::default(),
            select,
            _subscription: subscription,
        }
    }

    /// Opens the tattoo picker for `target`.
    pub(crate) fn open(&mut self, target: TattooTarget, cx: &mut gpui::App) {
        let remembered = self.remembered.get(&target.group_key).cloned();
        self.target.open(target);
        self.rebuild_list(remembered.as_deref(), cx);
    }

    fn rebuild_list(&mut self, preferred: Option<&str>, cx: &mut gpui::App) {
        let Some(target) = self.target.get() else {
            return;
        };
        let visible = listed_tattoos(&target.all_tattoos, self.show_legacy);
        let initial = preferred
            .filter(|name| visible.iter().any(|t| t.name == *name))
            .map(str::to_owned)
            .or_else(|| visible.first().map(|t| t.name.clone()));
        let selected_ix = initial
            .as_deref()
            .and_then(|name| visible.iter().position(|t| t.name == name));
        populate_tooltip_select(
            &self.select,
            visible.iter().map(|tattoo| {
                let mut option = SelectOption::new(tattoo.name.clone());
                option.icon = target
                    .icons
                    .get(&tattoo.icon)
                    .cloned()
                    .map(OptionIcon::Image);
                (option, tattoo.stats.as_slice())
            }),
            selected_ix,
            cx,
        );
        self.visible = visible;
        self.selected_name = initial;
    }

    /// Renders the `Replace Modifier of Node` modal when open.
    pub(crate) fn render<V: 'static>(
        &self,
        build: &BuildView,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let target = self.target.get()?.clone();
        let theme = Theme::get(modal.cx);
        let selected = self
            .selected_name
            .as_deref()
            .and_then(|name| self.visible.iter().find(|t| t.name == name))
            .cloned();
        let action_row =
            render_tattoo_actions(&target, selected.as_ref().map(|t| t.name.clone()), &modal);
        let status_row = render_tattoo_status(build, self.show_legacy, modal.access, modal.cx);

        Some(
            closeable_modal(
                "tattoo-picker-modal",
                "Replace Modifier of Node",
                false,
                modal.access,
                |s: &mut Self| s.target.close(),
                modal.cx,
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_color(theme.colors.text_muted).child("Modifier:"))
                    .child(div().flex_1().child(self.select.clone())),
            )
            .when_some(selected.as_ref(), |modal, tattoo| {
                modal.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text)
                        .children(tattoo.stats.iter().map(|line| div().child(line.clone()))),
                )
            })
            .child(action_row)
            .child(status_row)
            .into_any_element(),
        )
    }
}

fn render_tattoo_actions<V: 'static>(
    target: &TattooTarget,
    selected_name: Option<String>,
    modal: &ModalContext<'_, '_, V, TattooPickerState>,
) -> impl IntoElement {
    let access = modal.access;
    let add_entity = modal.cx.entity().downgrade();
    let reset_entity = modal.cx.entity().downgrade();
    let add_session = modal.session.clone();
    let reset_session = modal.session.clone();
    let add_group = target.group_key.clone();
    let reset_group = target.group_key.clone();
    let node_id = target.node_id;
    let replaced = target.replaced;

    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .child(
            Button::new("tattoo-picker-add", "Add")
                .primary()
                .disabled(selected_name.is_none())
                .on_click(move |_, _, cx| {
                    let Some(name) = selected_name.clone() else {
                        return;
                    };
                    let group = add_group.clone();
                    let name_mem = name.clone();
                    let _ = add_entity.update(cx, |view, cx| {
                        let state = access(view);
                        state.remembered.insert(group, name_mem);
                        state.target.close();
                        cx.notify();
                    });
                    add_session.update(cx, |session, cx| {
                        session.make_tree_choice(
                            TreeChoice::Tattoo {
                                node_id,
                                name: Some(name),
                            },
                            cx,
                        );
                    });
                }),
        )
        .child(
            Button::new("tattoo-picker-reset", "Reset Node").on_click(move |_, _, cx| {
                let group = reset_group.clone();
                let _ = reset_entity.update(cx, |view, cx| {
                    let state = access(view);
                    state.remembered.remove(&group);
                    state.target.close();
                    cx.notify();
                });
                if replaced {
                    reset_session.update(cx, |session, cx| {
                        session.make_tree_choice(
                            TreeChoice::Tattoo {
                                node_id,
                                name: None,
                            },
                            cx,
                        );
                    });
                }
            }),
        )
        .child(cancel_modal_button(
            "tattoo-picker-cancel",
            access,
            |s: &mut TattooPickerState| s.target.close(),
            modal.cx,
        ))
}

fn render_tattoo_status<V: 'static>(
    build: &BuildView,
    show_legacy: bool,
    access: fn(&mut V) -> &mut TattooPickerState,
    cx: &Context<V>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let (used, count_tip) = tattoo_count_summary(build);
    let over_limit = used > MAX_TATTOOS;
    let tip_shared: SharedString = count_tip.into();
    let legacy_entity = cx.entity().downgrade();

    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(10.))
        .child(
            div()
                .id("tattoo-count-btn")
                .px(px(8.))
                .py(px(3.))
                .border_1()
                .border_color(colors::border())
                .bg(theme.controls.button.bg.normal)
                .text_size(theme.text.compact)
                .flex()
                .items_center()
                .when(!tip_shared.is_empty(), |el| {
                    el.tooltip(move |_, cx| {
                        let text = tip_shared.clone();
                        cx.new(|_| TextTooltip(text)).into()
                    })
                })
                .child("Tattoo Count: ")
                .child(
                    div()
                        .when(over_limit, |el| el.text_color(colors::danger()))
                        .child(used.to_string()),
                )
                .child(format!("/{MAX_TATTOOS}")),
        )
        .child(
            Checkbox::new("tattoo-show-legacy", "Show Legacy Tattoos:", show_legacy)
                .label_before()
                .text_size(theme.text.compact)
                .on_change(move |checked, _, cx| {
                    let checked = *checked;
                    let _ = legacy_entity.update(cx, |view, cx| {
                        let state = access(view);
                        state.show_legacy = checked;
                        let current = state.selected_name.clone();
                        state.rebuild_list(current.as_deref(), cx);
                        cx.notify();
                    });
                }),
        )
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_fixtures::DesktopFixture;
    use pob_session::views::override_views::NodeOverrideView;
    use pob_session::views::tree::TattooView;
    use pob_session::{SessionKind, Sessions};

    use super::{listed_tattoos, tattoo_count_summary};

    #[test]
    fn filters_legacy_tattoos_and_groups_applied_count() -> Result<(), Box<dyn std::error::Error>> {
        let tattoos = vec![
            TattooView {
                name: "Tattoo of the Ramako Scout".to_owned(),
                icon: String::new(),
                stats: vec!["+6% Evasion".to_owned()],
                legacy: false,
            },
            TattooView {
                name: "Honoured Tattoo of the Makanga".to_owned(),
                icon: String::new(),
                stats: vec!["+1 to All Skills".to_owned()],
                legacy: true,
            },
        ];
        assert_eq!(listed_tattoos(&tattoos, false).len(), 1);
        let all = listed_tattoos(&tattoos, true);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].name, "Honoured Tattoo of the Makanga");

        let dir = DesktopFixture::new("tattoo_test")?;
        let mut build = Sessions::new(dir.root(), pob_session::assets::AssetStore::default())
            .open(SessionKind::Window, Game::Poe1)
            .1
            .new_build(Game::Poe1)?;
        build.node_overrides = vec![
            NodeOverrideView {
                node_id: 1,
                name: "Tattoo of the Arohongui Moonwarden".to_owned(),
                icon: None,
                active_effect_image: None,
                stats: vec![
                    "+6% to Cold Resistance".to_owned(),
                    "Limited to 50 Tattoos".to_owned(),
                ],
                variant_effect_id: None,
                runegraft: false,
            },
            NodeOverrideView {
                node_id: 2,
                name: "Tattoo of the Arohongui Moonwarden".to_owned(),
                icon: None,
                active_effect_image: None,
                stats: vec!["+6% to Cold Resistance".to_owned()],
                variant_effect_id: None,
                runegraft: false,
            },
            NodeOverrideView {
                node_id: 3,
                name: "Graft of the Soulwick".to_owned(),
                icon: None,
                active_effect_image: None,
                stats: vec!["Runegraft effect".to_owned()],
                variant_effect_id: None,
                runegraft: true,
            },
        ];
        let (count, tip) = tattoo_count_summary(&build);
        assert_eq!(count, 2);
        assert_eq!(tip, "(2) +6% to Cold Resistance");
        Ok(())
    }
}
