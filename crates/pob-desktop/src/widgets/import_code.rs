//! The import box of upstream `ImportTab.lua` and `PartyTab.lua`: a one-row text area for a
//! share code, build XML, or build site link, and a label that tells if the text is valid.

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::BuildInputKind;
use pob_session::{BuildSession, SessionError};
use rubigo::{TextArea, TextAreaEvent, Theme};

use crate::session::SessionController;
use crate::widgets::colors;

/// Width of the box (`22rem`).
const BOX_WIDTH: f32 = 352.;

/// The build that an import box read: its code or XML, and the build page that it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedCode {
    /// Share code or XML.
    pub code: String,
    /// The build site link of a downloaded build. `None` for a pasted code or XML.
    pub import_link: Option<String>,
}

/// Events of an [`ImportCodeBox`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportCodeEvent {
    /// The text changed.
    Change,
    /// The check of the text answered.
    Checked,
    /// The user pressed Enter in the box.
    Submit,
    /// [`ImportCodeBox::read`] has the build.
    Read(ImportedCode),
}

/// The label of upstream `importCodeState`: the check of the text, or the error of a download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeState {
    /// Label text.
    pub text: SharedString,
    /// Whether the text can be imported.
    pub valid: bool,
}

/// The answer of the check, and the error of a download, for the text that they belong to.
struct CheckResult {
    input: String,
    kind: BuildInputKind,
    error: Option<String>,
}

/// The label of upstream for what the text is.
fn kind_state(kind: &BuildInputKind) -> CodeState {
    let (text, valid) = match kind {
        BuildInputKind::Link { site, .. } => (format!("URL is valid ({site})"), true),
        BuildInputKind::Code => ("Code is valid".to_owned(), true),
        BuildInputKind::Xml => ("XML is valid".to_owned(), true),
        BuildInputKind::Planner => ("Build planner file is valid".to_owned(), true),
        BuildInputKind::Invalid => ("Invalid input".to_owned(), false),
    };
    CodeState {
        text: text.into(),
        valid,
    }
}

/// The text of an import box. The session checks each change, and a build site link downloads
/// when the owner reads the box.
pub struct ImportCodeBox {
    session: Entity<SessionController>,
    label: SharedString,
    is_bare: bool,
    area: Entity<TextArea>,
    input: String,
    result: Option<CheckResult>,
    fetching: bool,
    check: Option<Task<()>>,
    download: Option<Task<()>>,
    _subscription: Subscription,
}

impl EventEmitter<ImportCodeEvent> for ImportCodeBox {}

impl ImportCodeBox {
    /// Creates an empty box with `label` above it.
    pub fn new(
        session: Entity<SessionController>,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::build(session, label.into(), SharedString::default(), window, cx)
    }

    /// Creates an empty box that draws only its field, over the width of its container. `label`
    /// names the field for assistive technology, and the owner draws the [`Self::state`].
    pub fn bare(
        session: Entity<SessionController>,
        label: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut bare = Self::build(session, label.into(), placeholder.into(), window, cx);
        bare.is_bare = true;
        bare
    }

    fn build(
        session: Entity<SessionController>,
        label: SharedString,
        placeholder: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let area = cx.new(|cx| {
            TextArea::new(window, cx)
                .aria_label(label.clone())
                .placeholder(placeholder)
                .soft_wrap(false)
                .rows(1)
                .submit_on_enter(true)
                .like_input()
                .mono()
        });
        let subscription = cx.subscribe(&area, |this, area, event, cx| match event {
            TextAreaEvent::Change => {
                let text = area.read(cx).text().to_string();
                this.set_input(text, cx);
            }
            TextAreaEvent::Submit => cx.emit(ImportCodeEvent::Submit),
            TextAreaEvent::Undo | TextAreaEvent::Redo => {}
        });
        Self {
            session,
            label,
            is_bare: false,
            area,
            input: String::new(),
            result: None,
            fetching: false,
            check: None,
            download: None,
            _subscription: subscription,
        }
    }

    /// The text area of the box.
    #[must_use]
    pub const fn area(&self) -> &Entity<TextArea> {
        &self.area
    }

    /// The text in the box.
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// The check of the text. `None` while the box is empty or the check did not answer yet.
    #[must_use]
    pub fn state(&self) -> Option<CodeState> {
        let result = self.result.as_ref().filter(|r| r.input == self.input)?;
        Some(match &result.error {
            Some(error) => CodeState {
                text: error.clone().into(),
                valid: false,
            },
            None => kind_state(&result.kind),
        })
    }

    /// Whether a download of a build site link runs ("Retrieving paste..").
    #[must_use]
    pub const fn fetching(&self) -> bool {
        self.fetching
    }

    /// Whether the text is a build site link, which downloads its build.
    #[must_use]
    pub fn is_link(&self) -> bool {
        let is_link = |r: &CheckResult| matches!(r.kind, BuildInputKind::Link { .. });
        self.result.as_ref().is_some_and(is_link)
    }

    /// Why the last download failed.
    #[must_use]
    pub fn download_error(&self) -> Option<&str> {
        self.result.as_ref()?.error.as_deref()
    }

    /// The Import button label, including its state during a link download.
    #[must_use]
    pub const fn import_label(&self) -> &'static str {
        if self.fetching {
            "Retrieving paste.."
        } else {
            "Import"
        }
    }

    /// Whether the text is valid and no download runs. A link whose download failed can try again.
    #[must_use]
    pub fn can_import(&self) -> bool {
        let result = self.result.as_ref().filter(|r| r.input == self.input);
        !self.fetching && result.is_some_and(|r| r.kind != BuildInputKind::Invalid)
    }

    /// The focus handle of the text area of the box.
    #[must_use]
    pub fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.area.read(cx).focus_handle(cx)
    }

    /// Replaces the text, as when the user types it.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.area
            .update(cx, |area, cx| area.set_text(text.to_owned(), cx));
        self.set_input(text.to_owned(), cx);
    }

    /// Reads the build of a valid text, as upstream "Import": a link downloads it first. Sends
    /// [`ImportCodeEvent::Read`] when the build is there.
    pub fn read(&mut self, cx: &mut Context<Self>) {
        self.read_with(BuildSession::download_build_link, cx);
    }

    pub(crate) fn read_with(
        &mut self,
        download: impl FnOnce(&BuildSession, &str) -> Result<String, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.can_import() {
            return;
        }
        let Some(result) = self.result.as_mut() else {
            return;
        };
        result.error = None;
        if let BuildInputKind::Link { link, .. } = &result.kind {
            let link = link.clone();
            self.start_download(link, download, cx);
        } else {
            cx.emit(ImportCodeEvent::Read(ImportedCode {
                code: self.input.clone(),
                import_link: None,
            }));
        }
    }

    /// Drops a running download, so that it does not import a build.
    pub fn cancel_download(&mut self, cx: &mut Context<Self>) {
        if self.download.take().is_some() {
            self.fetching = false;
            cx.notify();
        }
    }

    fn set_input(&mut self, text: String, cx: &mut Context<Self>) {
        self.download = None;
        self.fetching = false;
        self.input.clone_from(&text);
        self.check = None;
        self.result = None;
        cx.emit(ImportCodeEvent::Change);
        if !text.is_empty() {
            let query = {
                let text = text.clone();
                self.session
                    .read(cx)
                    .query(move |session| session.check_build_input(&text), cx)
            };
            self.check = Some(cx.spawn(async move |this, cx| {
                // A text that the session cannot check is not valid.
                let kind = query.await.unwrap_or(BuildInputKind::Invalid);
                let _ = this.update(cx, |this, cx| {
                    if this.input == text {
                        this.result = Some(CheckResult {
                            input: text,
                            kind,
                            error: None,
                        });
                        cx.emit(ImportCodeEvent::Checked);
                        cx.notify();
                    }
                });
            }));
        }
        cx.notify();
    }

    fn start_download(
        &mut self,
        link: String,
        download: impl FnOnce(&BuildSession, &str) -> Result<String, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let input = self.input.clone();
        let query = {
            let input = input.clone();
            self.session
                .read(cx)
                .query(move |session| download(session, &input), cx)
        };
        self.fetching = true;
        self.download = Some(cx.spawn(async move |this, cx| {
            let downloaded = query.await;
            let _ = this.update(cx, |this, cx| {
                this.fetching = false;
                this.download = None;
                if this.input != input {
                    return;
                }
                match downloaded {
                    Ok(code) => cx.emit(ImportCodeEvent::Read(ImportedCode {
                        code,
                        import_link: Some(link),
                    })),
                    Err(err) => {
                        if let Some(result) = this.result.as_mut().filter(|r| r.input == input) {
                            result.error = Some(err.to_string());
                        }
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for ImportCodeBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_bare {
            return div().w_full().child(self.area.clone());
        }
        let theme = Theme::get(cx);
        let state = self.state();
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_color(theme.colors.text_muted)
                    .child(self.label.clone())
                    .child(div().w(px(BOX_WIDTH)).child(self.area.clone())),
            )
            .when_some(state, |row, state| {
                let color = if state.valid {
                    colors::ok()
                } else {
                    colors::danger()
                };
                row.child(
                    div()
                        .id("import-code-state")
                        .text_color(color)
                        .child(state.text),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use pob_build::BuildInputKind;

    use super::kind_state;

    #[test]
    fn labels_each_kind_as_upstream() {
        let link = BuildInputKind::Link {
            site: "pobb.in",
            link: "https://pobb.in/abc".to_owned(),
        };
        let labels: Vec<_> = [
            link,
            BuildInputKind::Code,
            BuildInputKind::Xml,
            BuildInputKind::Planner,
            BuildInputKind::Invalid,
        ]
        .iter()
        .map(|kind| {
            let state = kind_state(kind);
            (state.text.to_string(), state.valid)
        })
        .collect();
        assert_eq!(
            labels,
            [
                ("URL is valid (pobb.in)".to_owned(), true),
                ("Code is valid".to_owned(), true),
                ("XML is valid".to_owned(), true),
                ("Build planner file is valid".to_owned(), true),
                ("Invalid input".to_owned(), false),
            ]
        );
    }
}
