//! With Alt held, keywords in passive tooltip stat lines, mastery options, and reminder lines
//! open their popups.

use gpui::{Context, FocusHandle, IntoElement, Render, TestAppContext, Window};
use pob_session::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};
use rubigo::Theme;

use super::PassiveTooltip;
use crate::widgets::keywords::test_support::{
    char_point, hold_alt, hover_with_alt, inspect_root, open_with_poe2_glossary, release_alt,
};

struct TooltipView {
    focus: FocusHandle,
    node: TreeNodeView,
}

impl Render for TooltipView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        inspect_root(
            &self.focus,
            [PassiveTooltip::new(self.node.clone()).into_any_element()],
        )
    }
}

fn base_node(kind: TreeNodeKind) -> TreeNodeView {
    TreeNodeView {
        id: 42,
        name: "Kindle".to_owned(),
        x: 0.0,
        y: 0.0,
        kind,
        stats: Vec::new(),
        unsupported_lines: Vec::new(),
        reminder_text: Vec::new(),
        flavor_text: Vec::new(),
        recipe: Vec::new(),
        icon: None,
        inactive_icon: None,
        active_icon: None,
        active_effect_image: None,
        node_overlay: None,
        connection_art: None,
        ascendancy: false,
        ascendancy_name: None,
        mastery_effects: Vec::new(),
        choice: None,
        granted_skills: Vec::new(),
        only_weapon_set: false,
        quest_flag: false,
        unlock_ascendancy: None,
        variant_requirement: None,
    }
}

#[gpui::test]
fn keyword_in_passive_stat_and_reminder_opens_popup(cx: &mut TestAppContext) {
    let mut node = base_node(TreeNodeKind::Notable);
    node.stats = vec!["10% chance to Ignite".to_owned()];
    node.reminder_text = vec!["Deals Fire damage over time".to_owned()];
    let Some(cx) = open_with_poe2_glossary(cx, |focus, _, _| TooltipView { focus, node }) else {
        return;
    };
    let text_size = cx.update(|_, cx| Theme::get(cx).text.size);
    let small_size = cx.update(|_, cx| Theme::get(cx).text.small);
    hold_alt(cx);

    // "Ignite" starts at character 14 in "10% chance to Ignite".
    let stat_at = char_point("passive-stat-0", 15, text_size, cx);
    hover_with_alt(stat_at, cx);
    assert!(
        cx.debug_bounds("keyword-popup-0").is_some(),
        "hovering Ignite in passive stat line opens popup"
    );

    release_alt(cx);
    assert!(cx.debug_bounds("keyword-popup-0").is_none());
    hold_alt(cx);

    // "Fire" starts at character 6 in "Deals Fire damage over time".
    let reminder_at = char_point("passive-reminder-0", 7, small_size, cx);
    hover_with_alt(reminder_at, cx);
    assert!(
        cx.debug_bounds("keyword-popup-0").is_some(),
        "hovering Fire in passive reminder line opens popup"
    );
}

#[gpui::test]
fn keyword_in_mastery_option_opens_popup(cx: &mut TestAppContext) {
    let mut node = base_node(TreeNodeKind::Mastery);
    node.mastery_effects = vec![MasteryEffectView {
        id: 1,
        stats: vec!["Hits always Ignite".to_owned()],
        unsupported_lines: Vec::new(),
    }];
    let Some(cx) = open_with_poe2_glossary(cx, |focus, _, _| TooltipView { focus, node }) else {
        return;
    };
    let small_size = cx.update(|_, cx| Theme::get(cx).text.small);
    hold_alt(cx);

    // "Ignite" starts at character 12 in "Hits always Ignite".
    let mastery_at = char_point("passive-mastery-0-0", 13, small_size, cx);
    hover_with_alt(mastery_at, cx);
    assert!(
        cx.debug_bounds("keyword-popup-0").is_some(),
        "hovering Ignite in mastery option opens popup"
    );
}
