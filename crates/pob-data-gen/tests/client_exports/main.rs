//! Integration tests verifying the committed data files that come from the game client.

mod keywords;
mod reference;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const PINS_TOML: &str = include_str!("../../../../docs/upstream-pins.toml");
