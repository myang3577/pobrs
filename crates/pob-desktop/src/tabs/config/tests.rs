//! The effects of the check boxes on the build.

use gpui::TestAppContext;
use pob_build::CustomModifierInput;

use super::effects::Effect;
use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};

/// The effect that the tile of `id` shows.
fn effect(shell: &mut TestShell<'_>, id: &str) -> &'static str {
    shell.app.read_with(shell.cx, |app, cx| {
        let tab = app.config_tab().read(cx);
        match tab.effects.read(cx).get(id) {
            Effect::Pending => "pending",
            Effect::NoChange => "no change",
            Effect::Change(effect) if effect.improved => "gain",
            Effect::Change(_) => "loss",
        }
    })
}

fn set_modifiers(shell: &mut TestShell<'_>, text: &str) {
    let text = text.to_owned();
    shell.session.update(shell.cx, |session, cx| {
        session.run_edit(
            move |session| {
                session.set_custom_modifier_blocks(vec![CustomModifierInput {
                    title: "Default".to_owned(),
                    enabled: true,
                    text,
                }])
            },
            cx,
        );
    });
    shell.cx.run_until_parked();
}

#[gpui::test]
fn a_tile_shows_its_effect_on_the_current_build(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("config_effects", (1512., 827.), cx) else {
        return;
    };
    set_modifiers(&mut shell, "+500 to maximum Life while on Full Life");
    assert_eq!(effect(&mut shell, "conditionFullLife"), "pending");
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Configuration, cx));
    shell.cx.run_until_parked();
    assert_eq!(effect(&mut shell, "conditionFullLife"), "gain");
    assert_eq!(effect(&mut shell, "conditionLowLife"), "loss");

    set_modifiers(&mut shell, "+500 to maximum Life while on Low Life");
    assert_eq!(effect(&mut shell, "conditionFullLife"), "no change");
    assert_eq!(effect(&mut shell, "conditionLowLife"), "gain");
}
