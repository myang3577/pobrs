//! `Similar builds on poe.ninja`: a poe.ninja builds search for builds like the active build, as a
//! link that the user copies or opens. The app sends nothing to poe.ninja.

use gpui::{
    AnyElement, App, AppContext, ClipboardItem, Context, Div, Entity, EventEmitter, IntoElement,
    ParentElement, Render, ScrollHandle, SharedString, Styled, Subscription, Task, Window, div,
    prelude::*, px,
};
use pob_core::Game;
use pob_session::BuildView;
use pob_session::poe_ninja::{FilterGroup, SimilarBuildFilters, league_slug};
use rubigo::{Button, Checkbox, Modal, Scrollbar, TextInput, TextInputEvent, Theme};

use crate::dialogs::form_helpers::labeled_field;
use crate::dialogs::sets::render_error_box;
use crate::session::SessionController;

/// Events emitted by [`SimilarBuildsModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimilarBuildsEvent {
    /// The user closed the dialog.
    Close,
}

/// A league of each game, as an example in the league field.
const fn league_example(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "settlers",
        Game::Poe2 => "vaal",
    }
}

/// The dialog that makes a poe.ninja link to builds like the active build.
pub struct SimilarBuildsModal {
    session: Entity<SessionController>,
    game: Game,
    /// The filters that match the build. `None` until they load.
    candidates: Option<SimilarBuildFilters>,
    /// The checked filters.
    selection: SimilarBuildFilters,
    /// The link of the search. `None` while the league is empty or the filters load.
    url: Option<String>,
    league_input: Entity<TextInput>,
    link_input: Entity<TextInput>,
    filter_scroll: ScrollHandle,
    error: Option<String>,
    _load_task: Task<()>,
    remember_task: Option<Task<()>>,
    _subscription: Subscription,
}

impl EventEmitter<SimilarBuildsEvent> for SimilarBuildsModal {}

impl SimilarBuildsModal {
    /// Opens the dialog for `build` with the last league of its game.
    pub fn new(
        session: Entity<SessionController>,
        build: BuildView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = build.game;
        let league = session.read(cx).build_session().poe_ninja_league(game);
        let league_input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx)
                .placeholder(league_example(game))
                .aria_label("League");
            input.set_text(league, cx);
            input
        });
        let link_input = cx.new(|cx| {
            TextInput::new(window, cx)
                .read_only()
                .placeholder("Enter a league to generate a link")
                .aria_label("poe.ninja link")
        });
        let subscription = cx.subscribe(&league_input, |this, _, event, cx| {
            if matches!(event, TextInputEvent::Change) {
                this.league_changed(cx);
            }
        });
        let query = session
            .read(cx)
            .query(move |session| session.similar_build_filters(&build), cx);
        let load_task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(candidates) => {
                        this.selection = candidates.default_selection();
                        this.candidates = Some(candidates);
                        this.refresh_link(cx);
                    }
                    Err(error) => this.error = Some(error.to_string()),
                }
                cx.notify();
            });
        });
        Self {
            session,
            game,
            candidates: None,
            selection: SimilarBuildFilters::default(),
            url: None,
            league_input,
            link_input,
            filter_scroll: ScrollHandle::new(),
            error: None,
            _load_task: load_task,
            remember_task: None,
            _subscription: subscription,
        }
    }

    /// The link of the search. `None` while the league is empty or the filters load.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The text of the league field.
    #[must_use]
    pub fn league(&self, cx: &App) -> String {
        self.league_input.read(cx).text().to_string()
    }

    /// The error that the dialog shows, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Copies the link to the clipboard and remembers the league.
    pub fn copy_link(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.url.clone() {
            cx.write_to_clipboard(ClipboardItem::new_string(url));
            self.remember_league(cx);
        }
    }

    /// Opens the link in the browser of the system and remembers the league.
    pub fn open_link(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.url.clone() {
            cx.open_url(&url);
            self.remember_league(cx);
        }
    }

    /// Replaces a pasted poe.ninja builds URL with its league, then updates the link.
    fn league_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.league(cx);
        let slug = league_slug(&text);
        if slug != text {
            let slug = slug.to_owned();
            self.league_input
                .update(cx, |input, cx| input.set_text(slug, cx));
        }
        self.refresh_link(cx);
        cx.notify();
    }

    fn refresh_link(&mut self, cx: &mut Context<Self>) {
        let league = self.league(cx);
        self.url = self
            .candidates
            .as_ref()
            .and_then(|_| self.selection.search(self.game, &league).url().ok());
        let text = self.url.clone().unwrap_or_default();
        self.link_input
            .update(cx, |input, cx| input.set_text(text, cx));
    }

    fn set_checked(
        &mut self,
        (group, name): (FilterGroup, &str),
        checked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(candidates) = &self.candidates else {
            return;
        };
        self.selection
            .set_checked(candidates, (group, name), checked);
        self.refresh_link(cx);
        cx.notify();
    }

    fn remember_league(&mut self, cx: &mut Context<Self>) {
        let (game, league) = (self.game, self.league(cx));
        self.error = None;
        let query = self.session.read(cx).query(
            move |session| session.remember_poe_ninja_league(game, &league),
            cx,
        );
        self.remember_task = Some(cx.spawn(async move |this, cx| {
            if let Err(error) = query.await {
                let _ = this.update(cx, |this, cx| {
                    this.error = Some(error.to_string());
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }

    fn render_group(
        &self,
        candidates: &SimilarBuildFilters,
        group: FilterGroup,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let selected = self.selection.names(group);
        let checks = candidates.names(group).iter().map(|name| {
            let checked = selected.contains(name);
            let selector = format!("similar-builds-check-{name}");
            let target = name.clone();
            let entity = cx.entity().downgrade();
            div()
                .debug_selector(move || selector.clone())
                .child(
                    Checkbox::new(
                        SharedString::from(format!("similar-builds-{group:?}-{name}")),
                        name.clone(),
                        checked,
                    )
                    .on_change(move |&checked, _, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.set_checked((group, &target), checked, cx);
                        });
                    }),
                )
                .into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(theme.space.xs)
            .w(px(196.))
            .child(
                div()
                    .text_size(theme.text.compact)
                    .font_weight(theme.text.section_weight)
                    .text_color(theme.colors.text_muted)
                    .child(group.title()),
            )
            .children(checks)
    }

    /// The checkbox groups of the build. Groups without a filter do not show. Only this area
    /// scrolls, so the league, the link, and the buttons stay visible.
    fn render_filters(&self, candidates: &SimilarBuildFilters, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let groups: Vec<AnyElement> = FilterGroup::ALL
            .into_iter()
            .filter(|&group| !candidates.names(group).is_empty())
            .map(|group| self.render_group(candidates, group, cx).into_any_element())
            .collect();
        div()
            .relative()
            .flex()
            .min_h_0()
            .child(
                div()
                    .id("similar-builds-filters")
                    .debug_selector(|| "similar-builds-filters".to_owned())
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(theme.space.md)
                    .w_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.filter_scroll)
                    .children(groups),
            )
            .child(
                Scrollbar::vertical("similar-builds-filters-scrollbar", &self.filter_scroll)
                    .overlay(),
            )
    }
}

impl Render for SimilarBuildsModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let note = |text: SharedString| {
            div()
                .flex_none()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(text)
        };
        let example = league_example(self.game);
        let disabled = self.url.is_none();
        let close = cx.entity().downgrade();
        let copy = cx.entity().downgrade();
        let open = cx.entity().downgrade();

        Modal::new("similar-builds-modal", "Similar builds on poe.ninja")
            .w(px(680.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, |_, cx| cx.emit(SimilarBuildsEvent::Close));
            })
            .child(
                labeled_field(
                    "League",
                    div()
                        .debug_selector(|| "similar-builds-league".to_owned())
                        .child(self.league_input.clone()),
                    cx,
                )
                .flex_none(),
            )
            .child(note(
                format!(
                    "League slug used in the poe.ninja URL (for example, {example} or standard). \
                     You can also paste a poe.ninja builds URL."
                )
                .into(),
            ))
            .when_some(self.candidates.as_ref(), |modal, candidates| {
                modal.child(self.render_filters(candidates, cx))
            })
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "similar-builds-link".to_owned())
                    .child(self.link_input.clone()),
            )
            .child(note(
                "The link only includes the filters you check above. Nothing is sent to \
                 poe.ninja."
                    .into(),
            ))
            .when_some(self.error.as_deref(), |modal, error| {
                modal.child(render_error_box(error, cx).flex_none())
            })
            .footer(
                Button::new("similar-builds-copy", "Copy link")
                    .disabled(disabled)
                    .on_click(move |_, _, cx| {
                        let _ = copy.update(cx, Self::copy_link);
                    }),
            )
            .footer(
                Button::new("similar-builds-open", "Open in browser")
                    .disabled(disabled)
                    .on_click(move |_, _, cx| {
                        let _ = open.update(cx, Self::open_link);
                    }),
            )
    }
}
