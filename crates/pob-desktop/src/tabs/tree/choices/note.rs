//! `PoE` 2 node note editor modal (`Shift + Right-Click`) with `BuildPlanner` font and colour
//! markup buttons.

use std::ops::Range;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, Hsla, IntoElement, ParentElement, SharedString,
    Styled, Window, div, prelude::*, px, rgb,
};
use pob_workbench::edit::tree_choices::TreeChoice;
use rubigo::{Button, TextArea, Theme};

use super::{GenerationScoped, ModalContext, TargetSlot, cancel_modal_button, closeable_modal};
use crate::header::point_summary::TextTooltip;
use crate::widgets::colors;

const MARKUP_TIP: &str = "Click to insert tag, then type inside the curly braces.";

const FONT_TAGS: &[(&str, &str)] = &[
    ("Regular", "<r>"),
    ("Bold", "<b>"),
    ("Italic", "<i>"),
    ("Underline", "<u>"),
    ("Small", "<s>"),
    ("Medium", "<m>"),
    ("Large", "<l>"),
];

const COLOUR_TAGS: &[(&str, u32, &str)] = &[
    ("NORMAL", 0xc8_c8_c8, "<rgb(200, 200, 200)>"),
    ("MAGIC", 0x88_88_ff, "<rgb(136, 136, 255)>"),
    ("RARE", 0xff_ff_77, "<rgb(255, 255, 119)>"),
    ("UNIQUE", 0xaf_60_25, "<rgb(175, 96, 37)>"),
    ("RELIC", 0x60_c0_60, "<rgb(96, 192, 96)>"),
    ("GEM", 0x74_ca_bf, "<rgb(116, 202, 191)>"),
    ("FIRE", 0xb9_71_23, "<rgb(185, 113, 35)>"),
    ("COLD", 0x3f_6d_b3, "<rgb(63, 109, 179)>"),
    ("LIGHTNING", 0xad_aa_47, "<rgb(173, 170, 71)>"),
    ("CHAOS", 0xd0_20_90, "<rgb(208, 32, 144)>"),
    ("STRENGTH", 0xe0_50_30, "<rgb(224, 80, 48)>"),
    ("DEXTERITY", 0x70_ff_70, "<rgb(112, 255, 112)>"),
    ("INTELLIGENCE", 0x70_70_ff, "<rgb(112, 112, 255)>"),
    ("POSITIVE", 0x33_ff_77, "<rgb(51, 255, 119)>"),
    ("NEGATIVE", 0xdd_00_22, "<rgb(221, 0, 34)>"),
    ("WARNING", 0xff_99_22, "<rgb(255, 153, 34)>"),
    ("TIP", 0x80_a0_80, "<rgb(128, 160, 128)>"),
    ("CURRENCY", 0xaa_9e_82, "<rgb(170, 158, 130)>"),
];

/// Open note modal target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NodeNoteTarget {
    pub(crate) node_id: u32,
    pub(crate) node_name: String,
    pub(crate) generation: u64,
}

impl GenerationScoped for NodeNoteTarget {
    fn generation(&self) -> u64 {
        self.generation
    }
}

/// State of the `PoE` 2 node note editor modal.
pub(crate) struct NodeNoteState {
    pub(crate) target: TargetSlot<NodeNoteTarget>,
    input: Entity<TextArea>,
}

impl NodeNoteState {
    /// Creates the note modal state and its text area.
    pub(crate) fn new<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Self {
        let input = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label("Node note")
                .mono()
                .rows(10)
        });
        Self {
            target: TargetSlot::default(),
            input,
        }
    }

    /// Opens the modal for `target`, prefilled with `existing_text`.
    pub(crate) fn open(&mut self, target: NodeNoteTarget, existing_text: &str, cx: &mut App) {
        self.input
            .update(cx, |field, cx| field.set_text(existing_text, cx));
        self.target.open(target);
    }

    #[cfg(test)]
    pub(crate) fn input(&self) -> &Entity<TextArea> {
        &self.input
    }

    /// Renders `Note: {node_name}` modal when open.
    pub(crate) fn render<V: 'static>(
        &self,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let target = self.target.get()?;
        let node_id = target.node_id;
        let title = format!("Note: {}", target.node_name);
        let theme = Theme::get(modal.cx);
        let access = modal.access;
        let close = |s: &mut Self| s.target.close();
        let save_entity = modal.cx.entity().downgrade();
        let save_input = self.input.clone();
        let save_store = modal.store.clone();

        let font_items: Vec<_> = FONT_TAGS
            .iter()
            .map(|&(label, tag)| ("note-font", label, tag, theme.colors.text))
            .collect();
        let colour_items: Vec<_> = COLOUR_TAGS
            .iter()
            .map(|&(label, hex, tag)| ("note-color", label, tag, rgb(hex).into()))
            .collect();

        Some(
            closeable_modal("node-note-modal", title, true, access, close, modal.cx)
                .w(px(640.))
                .child(
                    div()
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text_muted)
                        .child(
                            "Note shown on this entry in the exported .build (BuildPlanner) file. \
                             Leave blank to remove. Buttons below wrap the selected text in BuildPlanner markup.",
                        ),
                )
                .child(render_markup_row(&self.input, &font_items, theme))
                .child(render_markup_row(&self.input, &colour_items, theme))
                .child(self.input.clone())
                .footer(Button::new("node-note-save", "Save").on_click(move |_, _, cx| {
                    let text = save_input.read(cx).text().to_string();
                    let _ = save_entity.update(cx, |view, cx| {
                        access(view).target.close();
                        cx.notify();
                    });
                    save_store.update(cx, |store, cx| {
                        store.make_tree_choice(TreeChoice::NodeNote { node_id, text }, cx);
                    });
                }))
                .footer(cancel_modal_button("node-note-cancel", access, close, modal.cx))
                .into_any_element(),
        )
    }
}

fn render_markup_row(
    input: &Entity<TextArea>,
    items: &[(&'static str, &'static str, &'static str, Hsla)],
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_wrap()
        .gap(px(4.))
        .children(items.iter().map(|&(prefix, label, tag, color)| {
            let field = input.clone();
            div()
                .id(SharedString::from(format!("{prefix}-{label}")))
                .px(px(6.))
                .py(px(2.))
                .bg(theme.controls.button.bg.normal)
                .border_1()
                .border_color(colors::border())
                .text_size(theme.text.compact)
                .text_color(color)
                .cursor_pointer()
                .hover(|s| s.bg(theme.controls.button.bg.hover))
                .tooltip(|_, cx| {
                    cx.new(|_| TextTooltip(SharedString::from(MARKUP_TIP)))
                        .into()
                })
                .on_click(move |_, window, cx| wrap_selection(&field, tag, window, cx))
                .child(label)
        }))
}

/// Wraps the selection of `input` in `open_tag` markup and focuses it with the caret placed as
/// [`insert_markup`] says.
pub(crate) fn wrap_selection(
    input: &Entity<TextArea>,
    open_tag: &str,
    window: &mut Window,
    cx: &mut App,
) {
    input.update(cx, |area, cx| {
        let edit = insert_markup(area.text(), area.selection(), open_tag);
        area.set_text(edit.text, cx);
        area.set_selection(edit.caret..edit.caret, window, cx);
    });
    let focus = input.read(cx).focus_handle(cx);
    window.focus(&focus, cx);
}

/// Text and caret after [`insert_markup`].
#[derive(Debug, PartialEq, Eq)]
struct MarkupEdit {
    text: String,
    caret: usize,
}

/// Wraps `selection` of `text` in `{open_tag}{{selected}}`. Puts the caret inside the braces when
/// nothing is selected, else after the closing brace.
fn insert_markup(text: &str, selection: Range<usize>, open_tag: &str) -> MarkupEdit {
    let (before, rest) = text.split_at(selection.start);
    let (selected, after) = rest.split_at(selection.end - selection.start);
    let wrapped = format!("{open_tag}{{{selected}}}");
    let caret = if selected.is_empty() {
        before.len() + wrapped.len() - 1
    } else {
        before.len() + wrapped.len()
    };
    MarkupEdit {
        text: format!("{before}{wrapped}{after}"),
        caret,
    }
}

#[cfg(test)]
mod tests {
    use super::{MarkupEdit, insert_markup};

    #[test]
    fn wraps_selected_text_and_puts_caret_after_the_closing_brace() {
        assert_eq!(
            insert_markup("hello world", 6..11, "<b>"),
            MarkupEdit {
                text: "hello <b>{world}".to_owned(),
                caret: 16,
            }
        );
    }

    #[test]
    fn puts_caret_inside_empty_braces_without_a_selection() {
        assert_eq!(
            insert_markup("hello <b>{world}", 16..16, "<i>"),
            MarkupEdit {
                text: "hello <b>{world}<i>{}".to_owned(),
                caret: 20,
            }
        );
    }
}
