//! Shared workspace modifier parser for `PoE` 1 integration tests.

use std::sync::LazyLock;

use pob_core::Game;
use pob_poe1::mod_parser::ModParser;

static SHIPPED_PARSER: LazyLock<ModParser> = LazyLock::new(|| {
    let (data, trees) = pob_fixtures::shipped_parser_inputs(Game::Poe1);
    ModParser::new(data, trees)
});

pub(crate) fn shipped_parser() -> &'static ModParser {
    &SHIPPED_PARSER
}
