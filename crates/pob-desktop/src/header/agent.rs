//! The agent popover of the header: the connection of an agent to this window, and what agents
//! changed in its build.

use std::time::Duration;

use gpui::{
    ClipboardItem, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString,
    Subscription, Task, Window, div, prelude::*, px, relative,
};
use rubigo::{Button, Chip, IconName, Theme};

use crate::session::{AgentActivityEntry, SessionController};
use crate::widgets::colors;
use crate::widgets::form::{error_banner, muted};
use crate::widgets::stat_deltas::render_stat_deltas;
use crate::windows::McpEndpointStatus;

/// How long a Copy button shows `"Copied"` before returning to its label.
const COPIED_FEEDBACK: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyTarget {
    Url,
    SessionId,
    ClaudeCode,
    Cursor,
}

/// The connection details, the session ID of the window, and the changes by agents.
pub struct AgentPanel {
    session: Entity<SessionController>,
    copied: Option<CopyTarget>,
    copied_timer: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl AgentPanel {
    /// Creates the panel for the build of `session`.
    pub fn new(session: Entity<SessionController>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe_global::<McpEndpointStatus>(|_, cx| cx.notify()),
        ];
        Self {
            session,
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

    /// A button that copies `text`, with `label` until the user copies it.
    fn copy_button(
        &self,
        (id, label): (&'static str, &'static str),
        target: CopyTarget,
        text: String,
        cx: &Context<Self>,
    ) -> Button {
        let is_copied = self.copied == Some(target);
        let (label, icon) = if is_copied {
            ("Copied", IconName::Check)
        } else {
            (label, IconName::Copy)
        };
        Button::new(id, label)
            .icon(icon)
            .on_click(cx.listener(move |this, _, _, cx| this.copy(target, text.clone(), cx)))
    }

    /// A value in the code font after its name, with a button that copies it.
    fn render_value(
        &self,
        name: &'static str,
        selector: &'static str,
        value: String,
        (id, target): (&'static str, CopyTarget),
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(muted(name, cx).flex_none().w(px(64.)))
            .child(
                div()
                    .debug_selector(move || selector.to_owned())
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .font_family(theme.text.mono_family.clone())
                    .text_size(theme.text.compact)
                    .child(value.clone()),
            )
            .child(self.copy_button((id, "Copy"), target, value, cx).compact())
    }

    fn render_endpoint(&self, status: &McpEndpointStatus, cx: &Context<Self>) -> Div {
        let url = status.url().to_owned();
        let (label, color) = match status {
            McpEndpointStatus::Listening { .. } => ("Ready", colors::ok()),
            McpEndpointStatus::Failed { .. } => ("Not ready", colors::danger()),
            McpEndpointStatus::NotStarted { .. } => ("Not running", colors::warn()),
        };
        let session_id = self.session.read(cx).build_session().id().to_string();
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .debug_selector(|| "agent-endpoint-status".to_owned())
                    .flex()
                    .child(Chip::new(label).text_color(color)),
            )
            .child(muted(
                "An agent can read this build and change it. You can undo each change.",
                cx,
            ))
            .when_some(status.error(), |col, error| {
                col.child(
                    error_banner(format!("Couldn't listen on {}: {error}", pob_mcp::ADDRESS))
                        .debug_selector(|| "agent-endpoint-error".to_owned()),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        self.copy_button(
                            ("agent-copy-claude", "Copy for Claude Code"),
                            CopyTarget::ClaudeCode,
                            Self::claude_code_command(&url),
                            cx,
                        )
                        .primary()
                        .tooltip("Copy the command that adds pobrs to Claude Code"),
                    )
                    .child(
                        self.copy_button(
                            ("agent-copy-cursor", "Copy for Cursor"),
                            CopyTarget::Cursor,
                            Self::cursor_config(&url),
                            cx,
                        )
                        .tooltip("Copy the entry for ~/.cursor/mcp.json"),
                    ),
            )
            .child(self.render_value(
                "Address",
                "agent-endpoint-url",
                url,
                ("agent-copy-url", CopyTarget::Url),
                cx,
            ))
            .child(self.render_value(
                "Session",
                "agent-session-id",
                session_id,
                ("agent-copy-session", CopyTarget::SessionId),
                cx,
            ))
    }

    fn render_activity(entries: &[AgentActivityEntry], cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let section = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(10.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Changes by agents"),
            );
        if entries.is_empty() {
            return section.child(
                muted("No agent changed this build yet.", cx)
                    .debug_selector(|| "agent-activity-empty".to_owned()),
            );
        }
        section.children(
            entries
                .iter()
                .enumerate()
                .map(|(index, entry)| render_activity_entry(index, entry, theme)),
        )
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
        .rounded(theme.border.radius)
        .bg(theme.colors.raised)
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

impl Render for AgentPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = cx
            .try_global::<McpEndpointStatus>()
            .cloned()
            .unwrap_or_default();
        div()
            .debug_selector(|| "agent-panel".to_owned())
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.render_endpoint(&status, cx))
            .child(Self::render_activity(
                self.session.read(cx).agent_activity(),
                cx,
            ))
    }
}
