//! The subjects of the Calcs tab, and the search over all of them.

use gpui::TestAppContext;
use pob_fixtures::DesktopFixture;
use pob_session::views::calcs_tab::CalcSubject;

use super::{LIFE_TOTAL, TestResult, check, open_calcs};

const HIT_DAMAGE_TOGGLE: &str = "grid-HitDamage-SkillHitDamage-toggle";

#[gpui::test]
fn a_subject_shows_its_cards_alone(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_subjects")?;
        let mut shell = open_calcs(&fixture, cx)?;
        assert!(shell.bounds(HIT_DAMAGE_TOGGLE).is_some(), "Damage is first");
        assert!(shell.bounds(LIFE_TOTAL).is_none());

        shell.click("calcs-subject-LifeAndMana")?;
        assert!(shell.bounds(LIFE_TOTAL).is_some());
        assert!(shell.bounds(HIT_DAMAGE_TOGGLE).is_none());
        assert!(
            shell.bounds("calcs-subject-Flasks").is_none(),
            "a subject without a section is not in the list"
        );
        Ok(())
    })());
}

#[gpui::test]
fn the_search_finds_rows_in_every_subject(cx: &mut TestAppContext) {
    check(&(|| -> TestResult {
        let fixture = DesktopFixture::new("calcs_search_subjects")?;
        let mut shell = open_calcs(&fixture, cx)?;
        shell.show_subject(CalcSubject::LifeAndMana);
        shell.click("grid-Life-Life-toggle")?;
        shell.show_subject(CalcSubject::Damage);

        shell.visual.simulate_keystrokes("secondary-f");
        shell.visual.simulate_input("total");
        shell.settle();
        assert!(
            shell.bounds(LIFE_TOTAL).is_some(),
            "a match shows from another subject and from a collapsed card"
        );
        assert!(
            shell.bounds(HIT_DAMAGE_TOGGLE).is_none(),
            "a search has no collapse button"
        );

        shell.visual.simulate_input("zzz");
        shell.settle();
        assert!(shell.bounds("calcs-note").is_some(), "no match");

        shell.click("calcs-subject-Damage")?;
        assert!(shell.bounds(HIT_DAMAGE_TOGGLE).is_some());
        let search = shell
            .calcs()
            .read_with(shell.visual, |tab, _| tab.search().clone());
        let text = search.read_with(shell.visual, |input, _| input.text().to_string());
        assert_eq!(text, "", "a subject clears the search");
        Ok(())
    })());
}
