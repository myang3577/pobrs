//! The Config view: the options of both builds side by side, their edits, the copy of the
//! compared config, the search, and Ctrl+F.

use gpui::TestAppContext;

use super::{CompareTest, OTHER_XML};
use crate::tabs::compare::CompareSubView;

const POWER: &str = "usePowerCharges";
const FRENZY: &str = "useFrenzyCharges";

impl CompareTest<'_> {
    /// Shows the Config view with all options that match `query`, with `OTHER_XML` as the
    /// compared build.
    fn open_config_view(&mut self, query: &str) {
        self.compare(OTHER_XML, "Rival");
        self.show(CompareSubView::Config);
        self.click("compare-config-show-all");
        self.search(query);
    }

    /// Puts `query` in the search, which Ctrl+F focuses.
    fn search(&mut self, query: &str) {
        self.cx.simulate_keystrokes("secondary-f");
        self.type_text(query);
    }

    fn toggle(&mut self, side: &str, option: &str) {
        self.click(&format!("compare-config-check-{side}-{option}"));
    }

    fn differs(&mut self, option: &str) -> bool {
        self.shows(&format!("compare-config-differs-{option}"))
    }

    /// The saved value of the input `name` in the active build, or in the compared build.
    fn saved(&mut self, primary: bool, name: &str) -> Option<String> {
        let model = self.model();
        let session = self.session.clone();
        let find = |build: &pob_session::BuildView| {
            build
                .config
                .iter()
                .find(|input| input.name == name)
                .map(|input| input.value.clone())
        };
        if primary {
            session.read_with(self.cx, |session, _| session.build().and_then(find))
        } else {
            model.read_with(self.cx, |model, _| model.compared().and_then(find))
        }
    }
}

#[gpui::test]
fn edits_each_build_and_marks_the_options_that_differ(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_config_edits", None, cx) else {
        return;
    };
    test.open_config_view("Charges");
    assert!(!test.differs(POWER));

    test.toggle("compared", POWER);
    assert!(test.differs(POWER));
    assert_eq!(test.saved(false, POWER).as_deref(), Some("true"));
    assert_eq!(test.saved(true, POWER), None, "the active build stays");

    test.toggle("primary", POWER);
    assert!(!test.differs(POWER));
    assert_eq!(test.saved(true, POWER).as_deref(), Some("true"));
}

#[gpui::test]
fn copies_the_config_of_the_compared_build_to_the_active_build(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_config_copy", None, cx) else {
        return;
    };
    test.open_config_view("Charges");
    test.toggle("compared", FRENZY);
    assert!(test.differs(FRENZY));
    test.click("compare-config-copy");
    assert_eq!(test.saved(true, FRENZY).as_deref(), Some("true"));
    assert!(!test.differs(FRENZY));
}

#[gpui::test]
fn the_menu_of_an_option_copies_the_compared_value(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_config_menu", None, cx) else {
        return;
    };
    test.open_config_view("Charges");
    test.toggle("compared", FRENZY);
    test.choose_in_menu(&format!("compare-config-row-{FRENZY}"), "down enter");
    assert_eq!(test.saved(true, FRENZY).as_deref(), Some("true"));
    assert!(!test.differs(FRENZY));
}

#[gpui::test]
fn changes_a_list_of_the_compared_build_only(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_config_list", None, cx) else {
        return;
    };
    test.open_config_view("resourceGain");
    test.click("compare-config-control-compared-resourceGainMode");
    test.cx.simulate_keystrokes("down enter");
    test.cx.run_until_parked();
    assert_eq!(
        test.saved(false, "resourceGainMode").as_deref(),
        Some("MAX")
    );
    assert_eq!(test.saved(true, "resourceGainMode"), None);
    assert!(test.differs("resourceGainMode"));
}

#[gpui::test]
fn filters_the_options_with_the_search_that_ctrl_f_focuses(cx: &mut TestAppContext) {
    let Some(mut test) = CompareTest::open("compare_config_search", None, cx) else {
        return;
    };
    test.open_config_view("Charges");
    assert!(test.shows(&format!("compare-config-row-{POWER}")));
    test.search("frenzy");
    assert!(test.shows(&format!("compare-config-row-{FRENZY}")));
    assert!(!test.shows(&format!("compare-config-row-{POWER}")));
}
