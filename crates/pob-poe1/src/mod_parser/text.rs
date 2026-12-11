//! Case changes of captured words.

/// `text` with an upper-case first letter (`firstToUpper`).
pub(super) fn title(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_default(|first| {
        let first = first.to_ascii_uppercase();
        std::iter::once(first).chain(chars).collect()
    })
}

/// `text` with an upper-case first letter in each word.
pub(super) fn title_words(text: &str) -> String {
    let words: Vec<String> = text.split(' ').map(title).collect();
    words.join(" ")
}

/// The words of `text` joined, each with an upper-case first letter.
pub(super) fn pascal(text: &str) -> String {
    text.split(' ').map(title).collect()
}
