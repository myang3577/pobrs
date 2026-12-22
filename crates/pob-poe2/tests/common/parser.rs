//! Shared workspace modifier parser for `PoE` 2 integration tests.

use std::sync::OnceLock;

use pob_core::Game;
use pob_poe2::mod_parser::ModParser;

pub(crate) fn shipped_parser() -> &'static ModParser {
    static PARSER: OnceLock<ModParser> = OnceLock::new();
    PARSER.get_or_init(|| {
        let (data, trees) = pob_fixtures::shipped_parser_inputs(Game::Poe2);
        ModParser::new(data, trees, pob_fixtures::cached_poe2_constants())
    })
}
