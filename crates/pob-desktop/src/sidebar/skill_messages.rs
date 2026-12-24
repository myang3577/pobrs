//! Messages of the main skill in the stat list (upstream `RefreshStatList`): the lines of
//! `infoMessage` and `infoMessage2` at the top, and the reason under "Skill disabled:".

use gpui::{Div, div, prelude::*, px};
use pob_build::SkillMessages;
use rubigo::Theme;

use crate::widgets::colors;

/// The centered lines of `messages`: `infoMessage` in the custom color, then `infoMessage2` in
/// grey. `None` without a message.
pub(super) fn render_skill_messages(
    id: &'static str,
    messages: &SkillMessages,
    theme: &Theme,
) -> Option<Div> {
    if messages.is_empty() {
        return None;
    }
    let custom = colors::tone_color(Some("custom"), theme.colors.text);
    let lines = messages.lines.iter().map(|line| (line, custom));
    let detail = messages
        .detail
        .iter()
        .map(|line| (line, theme.colors.text_muted));
    Some(
        div()
            .debug_selector(|| id.to_owned())
            .flex()
            .flex_col()
            .items_center()
            .mb(px(4.))
            .text_size(px(13.))
            .children(
                lines
                    .chain(detail)
                    .map(|(line, color)| div().text_color(color).child(line.clone())),
            ),
    )
}

/// The reason why the main skill cannot be used, centered under "Skill disabled:".
pub(super) fn render_disable_reason(reason: &str, theme: &Theme) -> Div {
    div()
        .debug_selector(|| "sidebar-disable-reason".to_owned())
        .flex()
        .justify_center()
        .mb(px(4.))
        .text_size(px(13.))
        .text_color(theme.colors.text)
        .child(reason.to_owned())
}

#[cfg(test)]
mod tests {
    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div, prelude::*};
    use pob_build::SkillMessages;
    use rubigo::Theme;

    use super::{render_disable_reason, render_skill_messages};

    /// The top of a stat list with messages and a reason.
    struct Messages {
        messages: SkillMessages,
        reason: Option<String>,
    }

    impl Render for Messages {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::get(cx);
            div()
                .size_full()
                .children(render_skill_messages(
                    "sidebar-player-messages",
                    &self.messages,
                    theme,
                ))
                .children(
                    self.reason
                        .as_deref()
                        .map(|reason| render_disable_reason(reason, theme)),
                )
        }
    }

    #[gpui::test]
    fn the_stat_list_shows_the_messages_and_the_disable_reason(cx: &mut TestAppContext) {
        assert!(cx.update(rubigo::init).is_ok());
        let messages = SkillMessages {
            lines: vec!["2 Mirage Archers using Tornado Shot".to_owned()],
            detail: Some("DPS reported assuming Self-Cast".to_owned()),
        };
        let (view, cx) = cx.add_window_view(|_, _| Messages {
            messages,
            reason: Some("This skill requires a Shield".to_owned()),
        });
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.debug_bounds("sidebar-player-messages").is_some());
        assert!(cx.debug_bounds("sidebar-disable-reason").is_some());

        view.update(cx, |view, cx| {
            view.messages = SkillMessages::default();
            view.reason = None;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.debug_bounds("sidebar-player-messages").is_none());
        assert!(cx.debug_bounds("sidebar-disable-reason").is_none());
    }
}
