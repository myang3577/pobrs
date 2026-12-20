use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::TestAppContext;
use pob_core::build_xml::PartyBox;

use super::PartyTest;
use crate::TabId;
use crate::widgets::import_code::ImportCodeBox;

const SUPPORT: &str = r#"<PathOfBuilding><Party><ExportedBuffs name="Aura">Vitality
150
50|Skill:Vitality|Life|INC|-|-|type=GlobalEffect/effectType=Aura
---</ExportedBuffs><ExportedBuffs name="Curse">--- Curse Limit ---
1
Enfeeble
100
false
---</ExportedBuffs></Party></PathOfBuilding>"#;
const BUILD_LINK: &str = "https://pobb.in/abc";

impl PartyTest<'_> {
    fn enter_input(&mut self, text: &str) {
        let code_box = self.tab.read_with(self.cx, |tab, _| tab.code_box.clone());
        let handle = code_box.read_with(self.cx, ImportCodeBox::focus_handle);
        self.cx.update(|window, cx| window.focus(&handle, cx));
        self.cx.simulate_keystrokes("secondary-a");
        self.paste(text);
    }

    fn import_support(&mut self) {
        self.enter_input(SUPPORT);
        self.click("party-import");
    }

    fn code_state(&mut self) -> (String, bool) {
        self.tab.read_with(self.cx, |tab, cx| {
            let code = tab.code_box.read(cx);
            (
                code.state()
                    .map_or_else(String::new, |state| state.text.to_string()),
                code.can_import(),
            )
        })
    }

    fn input(&mut self) -> String {
        self.tab
            .read_with(self.cx, |tab, cx| tab.code_box.read(cx).input().to_owned())
    }
}

#[gpui::test]
fn enter_imports_xml_and_retains_the_input_until_leaving(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_import_xml", cx) else {
        return;
    };
    test.enter_input("x");
    assert_eq!(test.code_state(), ("Invalid input".to_owned(), false));
    test.click("party-import");
    assert_eq!(test.text(PartyBox::Aura), "");
    test.enter_input(SUPPORT);
    assert_eq!(test.code_state(), ("XML is valid".to_owned(), true));
    test.cx.simulate_keystrokes("enter");
    test.cx.run_until_parked();
    assert!(test.text(PartyBox::Aura).starts_with("Vitality\n150"));
    assert_eq!(test.input(), SUPPORT);
    let summary = test
        .view()
        .and_then(|party| party.boxes.into_iter().find(|b| b.name == "Aura"))
        .map(|b| b.summary);
    assert_eq!(summary, Some(vec!["Vitality: 150%".to_owned()]));
    test.app
        .update(test.cx, |app, cx| app.select_tab(TabId::ImportExport, cx));
    test.app
        .update(test.cx, |app, cx| app.select_tab(TabId::Party, cx));
    test.cx.run_until_parked();
    assert_eq!(test.input(), "");
    assert!(test.text(PartyBox::Aura).starts_with("Vitality\n150"));
}

#[gpui::test]
fn a_build_link_downloads_once_and_imports_the_returned_buffs(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_import_link", cx) else {
        return;
    };
    test.enter_input(BUILD_LINK);
    assert_eq!(
        test.code_state(),
        ("URL is valid (pobb.in)".to_owned(), true)
    );
    let requests = Arc::new(AtomicUsize::new(0));
    let request_count = Arc::clone(&requests);
    let code = test.tab.read_with(test.cx, |tab, _| tab.code_box.clone());
    code.update(test.cx, |code, cx| {
        code.read_with(
            move |_, url| {
                assert_eq!(url, BUILD_LINK);
                let _ = request_count.fetch_add(1, Ordering::Relaxed);
                Ok(SUPPORT.to_owned())
            },
            cx,
        );
        assert_eq!(code.import_label(), "Retrieving paste..");
        assert!(!code.can_import());
    });
    test.cx.run_until_parked();
    assert_eq!(requests.load(Ordering::Relaxed), 1);
    assert!(test.text(PartyBox::Aura).starts_with("Vitality\n150"));
    assert_eq!(test.input(), BUILD_LINK);
    assert!(test.code_state().1);
}

#[gpui::test]
fn destination_and_append_control_import_and_clear(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_destination", cx) else {
        return;
    };
    test.import_support();
    assert!(test.text(PartyBox::Aura).starts_with("Vitality"));
    test.click("party-destination");
    test.cx.simulate_keystrokes("home down down down enter");
    test.click("party-append");
    assert_eq!(
        test.view().map(|party| (party.destination, party.append)),
        Some(("Curse".to_owned(), true))
    );
    test.click("party-clear");
    assert_eq!(test.text(PartyBox::Curse), "");
    assert!(test.text(PartyBox::Aura).starts_with("Vitality"));
    test.click("party-import");
    assert!(test.text(PartyBox::Curse).contains("Enfeeble"));
}

#[gpui::test]
fn disabling_and_rebuilding_changes_stats_and_keeps_the_buffs(cx: &mut TestAppContext) {
    let Some(mut test) = PartyTest::open("party_effects", cx) else {
        return;
    };
    test.import_support();
    let life = |test: &mut PartyTest<'_>| {
        test.session.read_with(test.cx, |session, _| {
            session
                .build()
                .and_then(|build| build.stats.get("Life").copied())
        })
    };
    let buffed = life(&mut test);
    test.click("party-disable-effects");
    assert_eq!(test.view().map(|party| party.effects_enabled), Some(false));
    assert!(
        life(&mut test)
            .zip(buffed)
            .is_some_and(|(disabled, buffed)| disabled < buffed)
    );
    let revision = test
        .session
        .read_with(test.cx, |session, _| session.build_revision());
    test.click("party-disable-effects");
    assert!(
        test.session
            .read_with(test.cx, |session, _| session.build_revision())
            > revision
    );
    assert!(test.text(PartyBox::Aura).starts_with("Vitality"));
    test.click("party-rebuild");
    assert_eq!(test.view().map(|party| party.effects_enabled), Some(true));
    assert_eq!(life(&mut test), buffed);
}
