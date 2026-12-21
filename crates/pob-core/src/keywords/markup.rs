//! Keyword links (`[Id]` and `[Id|Label]`) in the description of a keyword.

use super::Segment;

/// Splits `description` into text and keyword links. `[Id]` links to `Id` and shows `Id`;
/// `[Id|Label]` links to `Id` and shows `Label`. A bracket that does not hold a link stays text.
pub(super) fn parse_segments(description: &str) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut text = String::new();
    let mut rest = description;
    while let Some(open) = rest.find('[') {
        text.push_str(&rest[..open]);
        let tail = &rest[open + 1..];
        let found = tail
            .find(']')
            .and_then(|close| Some((link(&tail[..close])?, close)));
        let Some(((id, label), close)) = found else {
            text.push('[');
            rest = tail;
            continue;
        };
        if !text.is_empty() {
            segments.push(Segment::Text(std::mem::take(&mut text)));
        }
        segments.push(Segment::Link {
            id: id.to_owned(),
            label: label.to_owned(),
        });
        rest = &tail[close + 1..];
    }
    text.push_str(rest);
    if !text.is_empty() {
        segments.push(Segment::Text(text));
    }
    segments
}

/// The id and the shown text of the link `inner`, the text between `[` and `]`.
fn link(inner: &str) -> Option<(&str, &str)> {
    let (id, label) = inner.split_once('|').unwrap_or((inner, inner));
    let valid = !id.is_empty()
        && !label.is_empty()
        && !id.contains(char::is_whitespace)
        && !inner.contains('[')
        && !label.contains('|');
    valid.then_some((id, label))
}
