//! The effects of the check boxes on the build, the maximums of the counts, and the config sets.

use gpui::TestAppContext;
use pob_build::{ConfigOptionView, CustomModifierInput};
use pob_session::views::config_tab::{OptionRow, OptionValue};

use super::ConfigTab;
use super::effects::Effect;
use super::row::OptionModel;
use crate::tabs::TabId;
use crate::tabs::test_shell::{TestShell, open_test_shell};
use crate::widgets::context_menu::test_support::{labels, run};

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

fn open_page(shell: &mut TestShell<'_>) {
    shell
        .app
        .update(shell.cx, |app, cx| app.select_tab(TabId::Configuration, cx));
    shell.cx.run_until_parked();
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
    open_page(&mut shell);
    assert_eq!(effect(&mut shell, "conditionFullLife"), "gain");
    assert_eq!(effect(&mut shell, "conditionLowLife"), "loss");

    set_modifiers(&mut shell, "+500 to maximum Life while on Low Life");
    assert_eq!(effect(&mut shell, "conditionFullLife"), "no change");
    assert_eq!(effect(&mut shell, "conditionLowLife"), "gain");
}

/// The option `name` of the open tab, with an upstream label.
fn labeled(shell: &TestShell<'_>, name: &str, label: &str) -> Option<ConfigOptionView> {
    shell.app.read_with(shell.cx, |app, cx| {
        let sections = app.config_tab().read(cx).catalog.sections()?;
        let mut options = sections.iter().flat_map(|section| &section.options);
        let mut option = options.find(|option| option.name == name)?.clone();
        label.clone_into(&mut option.label);
        Some(option)
    })
}

#[gpui::test]
fn a_count_shows_the_maximum_that_the_build_has_now(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("config_maximum", (1512., 827.), cx) else {
        return;
    };
    let label = "# of Power Charges (if not maximum):";
    let option = labeled(&shell, "overridePowerCharges", label);
    assert!(option.is_some(), "the option loads");
    let Some(option) = option else {
        return;
    };
    let shows = |shell: &TestShell<'_>, shown: &str| {
        shell.session.read_with(shell.cx, |session, _| {
            let build = session.build()?;
            let value = OptionValue {
                saved: None,
                shown: shown.to_owned(),
                placeholder: String::new(),
                changed: false,
            };
            let row = OptionRow {
                option: &option,
                value,
            };
            let model = OptionModel::plain(row, build);
            let note = model.maximum_note().map(ToOwned::to_owned);
            Some((model.placeholder(), note))
        })
    };
    let expected = |maximum: &str, note: Option<&str>| {
        Some((format!("Max {maximum}"), note.map(ToOwned::to_owned)))
    };
    set_modifiers(&mut shell, "+2 to maximum Power Charges");
    let before = shows(&shell, "");
    set_modifiers(&mut shell, "+3 to maximum Power Charges");
    let maximum = shell.session.read_with(shell.cx, |session, _| {
        session.build()?.stats.get("PowerChargesMax").copied()
    });
    let maximum = maximum.map_or_default(|maximum| maximum.to_string());
    assert_ne!(before, shows(&shell, ""), "the maximum follows the build");
    assert_eq!(shows(&shell, ""), expected(&maximum, None));
    assert_eq!(shows(&shell, "1"), expected(&maximum, Some(&maximum)));
}

#[gpui::test]
fn the_list_of_config_sets_shows_from_two_sets(cx: &mut TestAppContext) {
    let Some(mut shell) = open_test_shell("config_sets", (1512., 827.), cx) else {
        return;
    };
    open_page(&mut shell);
    assert!(shell.cx.debug_bounds("config-more").is_some());
    assert!(shell.cx.debug_bounds("config-set-select").is_none());

    let app = shell.app.clone();
    let tab = app.read_with(shell.cx, |app, _| app.config_tab().downgrade());
    let entries = ConfigTab::more_entries(&tab);
    assert_eq!(labels(&entries), ["New config set", "Manage config sets…"]);
    assert_eq!(run(&entries, "New config set", shell.cx), Ok(()));
    assert!(shell.cx.debug_bounds("config-set-select").is_some());

    assert_eq!(run(&entries, "Manage config sets…", shell.cx), Ok(()));
    let open = tab.read_with(shell.cx, ConfigTab::has_open_modal);
    assert!(open.is_ok_and(|open| open), "the manager opens");
}
