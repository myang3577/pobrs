//! The accessible value and caret of a text control. Screen readers read the text from one text
//! run per line and the caret or selection from the text selection of the control.

use std::ops::Range;

use gpui::{
    Div, SharedString, Stateful, StatefulInteractiveElement,
    accesskit::{Node, NodeId, Role, TextPosition, TextSelection},
};

use super::buffer::TextBuffer;

/// Exposes the text of `buffer` as the value of `field`, and its selection as text runs.
pub(super) fn accessible_text(field: Stateful<Div>, buffer: &TextBuffer) -> Stateful<Div> {
    let text = buffer.text().clone();
    let selection = buffer.selected_range.clone();
    let reversed = buffer.selection_reversed;
    field
        .aria_value(text.clone())
        .a11y_synthetic_children(move |builder| {
            let runs = text_runs(&text);
            let ids: Vec<NodeId> = (0..runs.len())
                .map(|line| builder.synthetic_node_id(("text-run", line)))
                .collect();
            for (run, &id) in runs.iter().zip(&ids) {
                let mut node = Node::new(Role::TextRun);
                let run_text = &text[run.clone()];
                node.set_value(run_text);
                node.set_character_lengths(character_lengths(run_text));
                builder.push_child(id, node);
            }
            let position = |offset: usize| text_position(&text, &runs, &ids, offset);
            let (anchor, focus) = if reversed {
                (selection.end, selection.start)
            } else {
                (selection.start, selection.end)
            };
            builder.parent_node().set_text_selection(TextSelection {
                anchor: position(anchor),
                focus: position(focus),
            });
        })
}

/// The byte ranges of the lines of `text`, each with its line break. Empty text has one empty run.
fn text_runs(text: &str) -> Vec<Range<usize>> {
    let mut runs = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        runs.push(start..start + line.len());
        start += line.len();
    }
    if runs.is_empty() || text.ends_with('\n') {
        runs.push(start..start);
    }
    runs
}

/// The UTF-8 length of each character of `text`.
fn character_lengths(text: &str) -> Vec<u8> {
    text.chars()
        .map(|character| u8::try_from(character.len_utf8()).unwrap_or(u8::MAX))
        .collect()
}

/// The position of the byte `offset` of `text` in the run that holds it. An offset right after a
/// line break belongs to the next line, as the caret shows there.
fn text_position(
    text: &SharedString,
    runs: &[Range<usize>],
    ids: &[NodeId],
    offset: usize,
) -> TextPosition {
    let line = runs
        .iter()
        .position(|run| offset < run.end)
        .unwrap_or(runs.len().saturating_sub(1));
    let run = runs.get(line).cloned().unwrap_or_default();
    TextPosition {
        node: ids.get(line).copied().unwrap_or(NodeId(0)),
        character_index: text
            .get(run.start..offset)
            .map_or(0, |before| before.chars().count()),
    }
}

#[cfg(test)]
mod tests {
    use super::text_runs;

    #[test]
    fn runs_keep_line_breaks_and_end_with_an_empty_line_after_a_break() {
        assert_eq!(text_runs(""), vec![0..0]);
        assert_eq!(text_runs("ab"), vec![0..2]);
        assert_eq!(text_runs("ab\ncd"), vec![0..3, 3..5]);
        assert_eq!(text_runs("ab\n"), vec![0..3, 3..3]);
    }
}
