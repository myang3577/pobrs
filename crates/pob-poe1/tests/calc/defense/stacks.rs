//! Rage and Fortification stacks from the client character constants.

use crate::calc::fixtures::{START_NODE, eval_main};
use crate::{Spec, TestResult, constants, data, run};

#[test]
fn rage_loss_starts_after_the_client_rage_loss_delay() -> TestResult {
    let config = [r#"<Input name="customMods" string="Regenerate 1 Rage per second"/>"#];
    let spec = Spec {
        config: &config,
        ..Spec::default()
    };
    assert_eq!(
        run(&spec, &[START_NODE])?.stat("InherentRageLossDelay"),
        2.0
    );
    let mut consts = constants()?;
    consts.character.rage_loss_delay_ms = 3500.0;
    let out = eval_main(&data()?, &consts, &spec, &[START_NODE])?;
    assert_eq!(out.stat("InherentRageLossDelay"), 3.5);
    Ok(())
}

#[test]
fn fortification_over_the_base_maximum_reads_the_client_maximum() -> TestResult {
    let config = [
        r#"<Input name="buffFortification" boolean="true"/>"#,
        r#"<Input name="customMods" string="+3 to maximum Fortification"/>"#,
    ];
    let spec = Spec {
        config: &config,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("FortificationStacks"), 23.0);
    assert_eq!(out.stat("FortificationStacksOver20"), 3.0);
    let mut consts = constants()?;
    consts.character.base_max_fortification = 25.0;
    let out = eval_main(&data()?, &consts, &spec, &[START_NODE])?;
    assert_eq!(out.stat("FortificationStacks"), 28.0);
    assert_eq!(out.stat("FortificationStacksOver20"), 3.0);
    Ok(())
}
