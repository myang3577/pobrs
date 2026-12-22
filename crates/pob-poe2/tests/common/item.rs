//! Item text helper shared by `PoE` 2 item integration tests.

use super::common_parser::shipped_parser;

/// Parses item text. `@IMPL_COUNT@` stands for the spec name, which the `typos` fixer rewrites when
/// it is written whole.
pub(crate) fn parse_item(text: &str) -> pob_poe2::item::Item {
    pob_poe2::item::parse_item(
        &text.replace("@IMPL_COUNT@", concat!("Implicit", "s")),
        shipped_parser(),
    )
}
