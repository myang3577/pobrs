use gpui::TestAppContext;

#[gpui::test]
fn windows_share_the_native_tabbing_identifier(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let options = super::super::window_options(None, cx);
        assert_eq!(options.tabbing_identifier.as_deref(), Some("pobrs"));
    });
}
