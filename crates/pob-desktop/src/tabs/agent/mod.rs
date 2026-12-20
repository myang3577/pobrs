//! Agent tab: MCP endpoint status and setup commands, this window's session ID, and the in-memory
//! activity log of agent changes to this window's build.

use std::time::Duration;

use gpui::{
    ClipboardItem, Context, Div, Entity, FontWeight, IntoElement, Render, ScrollHandle,
    SharedString, Subscription, Task, Window, div, prelude::*, px, relative,
};
use rubigo::{Button, ScrollArea, ScrollAxes, Scrollbar, Theme};

use crate::session::{AgentActivityEntry, SessionController};
use crate::widgets::colors;
use crate::widgets::form::{error_banner, heading, muted};
use crate::widgets::stat_deltas::render_stat_deltas;
use crate::windows::McpEndpointStatus;

/// How long a Copy button shows `"Copied"` before returning to `"Copy"`.
const COPIED_FEEDBACK: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyTarget {
    Url,
    SessionId,
    ClaudeCode,
    Cursor,
}

/// Workspace tab showing MCP connection details, window session ID, and agent build activity.
pub struct AgentTab {
    session: Entity<SessionController>,
    scroll: ScrollHandle,
    copied: Option<CopyTarget>,
    copied_timer: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl AgentTab {
    /// Creates the Agent tab bound to `session`.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe_global::<McpEndpointStatus>(|_, cx| cx.notify()),
        ];
        Self {
            session,
            scroll: ScrollHandle::new(),
            copied: None,
            copied_timer: None,
            _subscriptions: subscriptions,
        }
    }

    /// Claude Code CLI command to register the MCP endpoint at `url`.
    #[must_use]
    pub fn claude_code_command(url: &str) -> String {
        format!("claude mcp add --transport http pobrs --scope user {url}")
    }

    /// Cursor `~/.cursor/mcp.json` snippet for the MCP endpoint at `url`.
    #[must_use]
    pub fn cursor_config(url: &str) -> String {
        format!("{{ \"mcpServers\": {{ \"pobrs\": {{ \"url\": \"{url}\" }} }} }}")
    }

    fn copy(&mut self, target: CopyTarget, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = Some(target);
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FEEDBACK).await;
            let _ = this.update(cx, |this, cx| {
                if this.copied == Some(target) {
                    this.copied = None;
                    cx.notify();
                }
            });
        });
        self.copied_timer = Some(timer);
        cx.notify();
    }

    fn copy_button(
        &self,
        id: &'static str,
        target: CopyTarget,
        text: String,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let label = if self.copied == Some(target) {
            "Copied"
        } else {
            "Copy"
        };
        Button::new(id, label)
            .compact()
            .flex_none()
            .on_click(cx.listener(move |this, _, _, cx| this.copy(target, text.clone(), cx)))
    }

    fn render_endpoint(&self, status: &McpEndpointStatus, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let url = status.url().to_owned();
        let (badge, badge_color) = match status {
            McpEndpointStatus::Listening { .. } => ("Listening", colors::ok()),
            McpEndpointStatus::Failed { .. } => ("Not Listening", colors::danger()),
            McpEndpointStatus::NotStarted { .. } => ("Not Running", colors::warn()),
        };
        let session_id = self.session.read(cx).build_session().id().to_string();
        let claude_cmd = Self::claude_code_command(&url);
        let cursor_json = Self::cursor_config(&url);

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .debug_selector(|| "agent-endpoint-status".to_owned())
                            .px(px(9.6))
                            .py(px(2.4))
                            .border_1()
                            .border_color(badge_color)
                            .text_color(badge_color)
                            .text_size(theme.text.small)
                            .child(badge),
                    )
                    .child(
                        div()
                            .debug_selector(|| "agent-endpoint-url".to_owned())
                            .font_family(theme.text.mono_family.clone())
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text)
                            .child(url.clone()),
                    )
                    .child(self.copy_button("agent-copy-url", CopyTarget::Url, url, cx)),
            )
            .when_some(status.error(), |col, error| {
                col.child(
                    error_banner(format!("Cannot listen on {}: {error}", pob_mcp::ADDRESS))
                        .debug_selector(|| "agent-endpoint-error".to_owned()),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(muted("Window session:", cx))
                    .child(
                        div()
                            .debug_selector(|| "agent-session-id".to_owned())
                            .px(px(7.))
                            .py(px(1.5))
                            .bg(theme.colors.surface)
                            .border_1()
                            .border_color(theme.colors.hairline)
                            .font_family(theme.text.mono_family.clone())
                            .text_size(theme.text.compact)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.colors.text)
                            .child(session_id.clone()),
                    )
                    .child(self.copy_button(
                        "agent-copy-session",
                        CopyTarget::SessionId,
                        session_id,
                        cx,
                    )),
            )
            .child(self.render_setup_line(
                "Claude Code",
                "agent-setup-claude",
                "agent-copy-claude",
                CopyTarget::ClaudeCode,
                claude_cmd,
                cx,
            ))
            .child(self.render_setup_line(
                "Cursor (~/.cursor/mcp.json)",
                "agent-setup-cursor",
                "agent-copy-cursor",
                CopyTarget::Cursor,
                cursor_json,
                cx,
            ))
    }

    fn render_setup_line(
        &self,
        title: &'static str,
        selector: &'static str,
        copy_id: &'static str,
        target: CopyTarget,
        command: String,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(muted(title, cx).text_size(theme.text.small))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .debug_selector(move || selector.to_owned())
                            .flex_1()
                            .min_w_0()
                            .px(px(10.))
                            .py(px(6.))
                            .bg(theme.colors.surface)
                            .border_1()
                            .border_color(theme.colors.hairline)
                            .font_family(theme.text.mono_family.clone())
                            .text_size(theme.text.small)
                            .text_color(theme.colors.text)
                            .child(command.clone()),
                    )
                    .child(self.copy_button(copy_id, target, command, cx)),
            )
    }

    fn render_activity(entries: &[AgentActivityEntry], cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let mut section = div().flex().flex_col().gap(px(8.)).child(
            muted(
                "Changes made by agents to this window's build, newest first. Use Undo to revert.",
                cx,
            )
            .text_size(theme.text.small),
        );

        if entries.is_empty() {
            return section.child(
                div()
                    .debug_selector(|| "agent-activity-empty".to_owned())
                    .py(px(8.))
                    .text_color(theme.colors.text_muted)
                    .child("No agent activity in this window yet."),
            );
        }

        for (index, entry) in entries.iter().enumerate() {
            section = section.child(render_activity_entry(index, entry, theme));
        }
        section
    }
}

fn render_activity_entry(index: usize, entry: &AgentActivityEntry, theme: &Theme) -> Div {
    let time: SharedString = entry.time.clone().into();
    let label: SharedString = entry.label.clone().into();
    div()
        .debug_selector(move || format!("agent-activity-{index}"))
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(10.))
        .bg(theme.colors.surface)
        .border_1()
        .border_color(theme.colors.hairline)
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text)
                        .child(label),
                )
                .child(
                    div()
                        .flex_none()
                        .font_family(theme.text.mono_family.clone())
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text_muted)
                        .child(time),
                ),
        )
        .when(!entry.changes.is_empty(), |card| {
            card.child(
                div()
                    .debug_selector(move || format!("agent-activity-deltas-{index}"))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(theme.text.small)
                    .line_height(relative(1.3))
                    .children(render_stat_deltas(&entry.changes)),
            )
        })
}

impl Render for AgentTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let status = cx
            .try_global::<McpEndpointStatus>()
            .cloned()
            .unwrap_or_default();
        let entries = self.session.read(cx).agent_activity().to_vec();

        div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .scroll_area("agent-tab", ScrollAxes::Vertical, &self.scroll)
                    .debug_selector(|| "agent-tab".to_owned())
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(16.))
                    .min_h_0()
                    .text_size(theme.text.size)
                    .line_height(relative(theme.text.line_height))
                    .child(heading("MCP Endpoint"))
                    .child(self.render_endpoint(&status, cx))
                    .child(heading("Activity"))
                    .child(Self::render_activity(&entries, cx)),
            )
            .child(
                Scrollbar::vertical("agent-tab-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }
}
