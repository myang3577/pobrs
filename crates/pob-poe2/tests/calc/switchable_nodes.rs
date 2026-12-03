//! Switchable passive nodes take the stats of the option for the build class.

use crate::{NO_QUESTS, build, num, run};

#[test]
fn switchable_node_uses_the_option_of_the_build_class() -> Result<(), String> {
    let plain = run(&build(1, "1", "", "", NO_QUESTS)?)?;
    let switched = run(&build(1, "1,13", "", "", NO_QUESTS)?)?;
    assert_eq!(num(&switched, "Spirit"), 30.0);
    assert_eq!(num(&switched, "Life"), num(&plain, "Life"));
    Ok(())
}
