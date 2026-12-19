//! Node power and the timeless finder on real builds of the parity corpus, with values that
//! upstream gives. Like `task parity`, the tests need the sibling `pobrs-parity` checkout and the
//! exported game data, and they pass without a check when one of them is missing.

mod corpus;
mod jewel_comparison;
mod node_power;
mod timeless;

type TestResult = Result<(), Box<dyn std::error::Error>>;
