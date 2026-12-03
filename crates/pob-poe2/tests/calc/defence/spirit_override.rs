//! The `OVERRIDE` of the Spirit pool and the zero-Spirit guard.

use crate::{NO_QUESTS, build, num, run};

fn spirit(nodes: &str, config: &str) -> Result<f64, String> {
    let config = format!("{NO_QUESTS}{config}");
    Ok(num(&run(&build(1, nodes, "", "", &config)?)?, "Spirit"))
}

#[test]
fn spirit_override_replaces_the_base_and_zero_base_stays_zero() -> Result<(), String> {
    // Without base Spirit the pool is 0, not the minimum of 1 of the other pools.
    assert_eq!(spirit("1", "")?, 0.0);
    assert_eq!(spirit("1,8", "")?, 30.0);
    let no_spirit = r#"<Input name="customMods" string="You have no Spirit"/>"#;
    assert_eq!(spirit("1,8", no_spirit)?, 0.0);
    assert_eq!(spirit("1", no_spirit)?, 0.0);
    Ok(())
}
