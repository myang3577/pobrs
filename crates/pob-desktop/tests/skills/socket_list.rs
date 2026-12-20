//! The Socket Groups list scrolls the group that the keys select into view.

use gpui::TestAppContext;
use pob_desktop::TabId;

use crate::open_skills_tab;
use crate::scroll::assert_keys_scroll_to;

#[gpui::test]
fn end_scrolls_the_last_socket_group_into_view(cx: &mut TestAppContext) {
    let Some((_fixture, app, session, visual)) = open_skills_tab("skills_list_scroll", cx) else {
        return;
    };
    session.update(visual, |session, cx| {
        for index in 0..25 {
            session.run_edit(
                move |session| session.add_skill_group(Some(format!("Group {index}")), None),
                cx,
            );
        }
    });
    visual.run_until_parked();
    app.update(visual, |app, cx| app.select_tab(TabId::Skills, cx));
    visual.run_until_parked();
    let groups = session.read_with(visual, |s, _| s.build().map_or(0, |b| b.skills.len()));
    assert_eq!(groups, 25);
    assert_keys_scroll_to(
        visual,
        ("socket-group-row-0", "socket-group-row-24"),
        "end",
        1,
        300.,
    );
}
