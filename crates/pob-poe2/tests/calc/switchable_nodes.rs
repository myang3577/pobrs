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

#[test]
fn switchable_node_uses_the_ascendancy_option_when_the_class_has_none() -> Result<(), String> {
    let mut doc = build(1, "1,13", "", "", NO_QUESTS)?;
    doc.meta.class_name = Some("Mercenary".to_owned());
    doc.meta.ascend_class_name = Some("Chronomancer".to_owned());
    assert_eq!(num(&run(&doc)?, "Spirit"), 45.0);
    // The class option wins over the ascendancy option.
    doc.meta.class_name = Some("Sorceress".to_owned());
    assert_eq!(num(&run(&doc)?, "Spirit"), 30.0);
    Ok(())
}
