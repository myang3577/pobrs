//! The custom modifier groups of the active config set (upstream `CustomModBlockControl`). Each
//! edit becomes part of the build at once; edits during a send wait together as one.

mod lines;
mod render;
#[cfg(test)]
mod tests;

use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, Pixels, Subscription, Window, px,
};
use pob_build::{BuildError, CustomModifierInput};
use pob_core::Game;
use pob_session::views::config_tab::custom_mods::{
    append_line, default_group, new_group, save_groups,
};
use pob_session::views::config_views::CustomModBlockView;
use pob_session::{BuildSession, BuildView, SessionError};
use rubigo::{ColorSpan, TextArea, TextAreaEvent, TextInput, TextInputEvent};

use self::lines::LineSupport;
use super::browser::{ModBrowser, ModBrowserEvent};
use super::preview::{Preview, PreviewTarget};
use crate::session::SessionController;
use crate::session::outbox::Outbox;
use crate::widgets::colors;
use crate::widgets::input::focus_within::FocusWithin;

/// Height of a new modifier editor.
const EDITOR_HEIGHT: f32 = 80.;
/// Size of the editor text (0.85rem).
const EDITOR_TEXT_SIZE: f32 = 13.6;

/// A group with its title field and modifier editor.
struct Block {
    /// Identifies the group while groups before it are deleted.
    key: usize,
    view: CustomModBlockView,
    title: Entity<TextInput>,
    area: Entity<TextArea>,
    /// Makes the focus on the enable check box count as a hover.
    enable_focus: FocusWithin,
    height: Pixels,
    _subscriptions: [Subscription; 2],
}

/// The Mod Browser that adds a line to a group.
struct OpenBrowser {
    key: usize,
    browser: Entity<ModBrowser>,
    _subscription: Subscription,
}

/// The custom modifiers section of the Configuration tab.
pub(super) struct CustomMods {
    session: Entity<SessionController>,
    blocks: Vec<Block>,
    next_key: usize,
    outbox: Outbox<GroupsSend>,
    /// The build generation and config set that the groups are of.
    scope: Option<(u64, u32)>,
    game: Option<Game>,
    lines: LineSupport,
    preview: Entity<Preview>,
    /// The group whose enable check box is under the pointer.
    hovered: Option<usize>,
    browser: Option<OpenBrowser>,
    _subscriptions: Vec<Subscription>,
}

/// The groups that `saved` stands for: the default group when the build has none.
fn shown_groups(saved: &[CustomModBlockView]) -> Vec<CustomModBlockView> {
    if saved.is_empty() {
        vec![default_group()]
    } else {
        saved.to_vec()
    }
}

/// The groups that a send writes, and the config set that they are of.
struct GroupsSend {
    config_set: u32,
    groups: Vec<CustomModifierInput>,
}

/// Writes the groups to the build. A send that waited behind a switch to another config set
/// changes nothing: the groups are of the set that the switch replaced.
fn send_groups(session: &BuildSession, send: GroupsSend) -> Result<BuildView, SessionError> {
    if session.active_config_set()? == Some(send.config_set) {
        session.set_custom_modifier_blocks(send.groups)
    } else {
        session
            .build_view()?
            .ok_or_else(|| BuildError::NoActiveBuild.into())
    }
}

/// The name of a group: its title, or its number without one.
fn group_label(view: &CustomModBlockView, index: usize) -> String {
    let title = view.title.trim();
    if title.is_empty() {
        format!("Group {}", index + 1)
    } else {
        title.to_owned()
    }
}

fn inputs(saved: &[CustomModBlockView]) -> Vec<CustomModifierInput> {
    saved
        .iter()
        .map(|block| CustomModifierInput {
            title: block.title.clone(),
            enabled: block.enabled,
            text: block.text.clone(),
        })
        .collect()
}

impl CustomMods {
    pub(super) fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let preview = cx.new(|_| Preview::default());
        let subscriptions = vec![
            cx.observe_in(&session, window, |this, _, window, cx| {
                this.sync(window, cx);
            }),
            cx.observe(&preview, |_, _, cx| cx.notify()),
        ];
        let mut mods = Self {
            session,
            blocks: Vec::new(),
            next_key: 0,
            outbox: Outbox::default(),
            scope: None,
            game: None,
            lines: LineSupport::default(),
            preview,
            hovered: None,
            browser: None,
            _subscriptions: subscriptions,
        };
        mods.sync(window, cx);
        mods
    }

    fn views(&self) -> Vec<CustomModBlockView> {
        self.blocks.iter().map(|block| block.view.clone()).collect()
    }

    /// Follows the build: another build or config set replaces the groups, and a change from
    /// outside the editor, such as an undo, shows when no edit waits.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (scope, saved, game) = {
            let session = self.session.read(cx);
            let Some(build) = session.build() else {
                return;
            };
            (
                (session.build_generation(), build.sets.active_config_set),
                build.custom_mod_blocks.clone(),
                build.game,
            )
        };
        self.game = Some(game);
        if self.scope != Some(scope) {
            self.scope = Some(scope);
            self.outbox.clear();
            self.hovered = None;
            self.browser = None;
            self.show(shown_groups(&saved), window, cx);
        } else if !self.outbox.is_pending() && save_groups(&self.views()) != inputs(&saved) {
            self.show(shown_groups(&saved), window, cx);
        }
        self.check_lines(cx);
        self.refresh_preview(cx);
        cx.notify();
    }

    /// Shows `views`, and keeps the fields of the groups that stay.
    fn show(
        &mut self,
        views: Vec<CustomModBlockView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.blocks.truncate(views.len());
        for (index, view) in views.into_iter().enumerate() {
            if let Some(block) = self.blocks.get_mut(index) {
                let (title, text) = (view.title.clone(), view.text.clone());
                block.title.update(cx, |input, cx| {
                    if input.text().as_ref() != title {
                        input.set_text(title, cx);
                    }
                });
                block.area.update(cx, |area, cx| {
                    if area.text().as_ref() != text {
                        area.set_text(text, cx);
                    }
                });
                block.view = view;
            } else {
                let block = self.new_block(view, window, cx);
                self.blocks.push(block);
            }
        }
        self.color_lines(cx);
        self.name_fields(cx);
    }

    /// Names the fields of each group for assistive technology after its title and place.
    fn name_fields(&self, cx: &mut Context<Self>) {
        for (index, block) in self.blocks.iter().enumerate() {
            let label = group_label(&block.view, index);
            block.title.update(cx, |input, cx| {
                input.set_aria_label(format!("Group {} title", index + 1), cx);
            });
            block.area.update(cx, |area, cx| {
                area.set_aria_label(format!("{label} modifiers"), cx);
            });
        }
    }

    fn new_block(
        &mut self,
        view: CustomModBlockView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Block {
        let key = self.next_key;
        self.next_key += 1;
        let title = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text(view.title.clone(), cx);
            input
        });
        let area = cx.new(|cx| {
            TextArea::new(window, cx)
                .text_size(px(EDITOR_TEXT_SIZE))
                .line_height(1.35)
                .text_content(view.text.clone())
        });
        let subscriptions = [
            cx.subscribe(&title, move |this, input, event, cx| {
                if *event == TextInputEvent::Change {
                    let text = input.read(cx).text().to_string();
                    this.edit(key, cx, |view| view.title = text);
                }
            }),
            cx.subscribe(&area, move |this, area, event, cx| {
                if *event == TextAreaEvent::Change {
                    let text = area.read(cx).text().to_string();
                    this.edit(key, cx, |view| view.text = text);
                    this.check_lines(cx);
                    this.color_lines(cx);
                }
            }),
        ];
        let enable_focus = FocusWithin::new(window, cx, move |this: &mut Self, focused, cx| {
            this.set_hovered(key, focused, cx);
        });
        Block {
            key,
            view,
            title,
            area,
            enable_focus,
            height: px(EDITOR_HEIGHT),
            _subscriptions: subscriptions,
        }
    }

    fn index_of(&self, key: usize) -> Option<usize> {
        self.blocks.iter().position(|block| block.key == key)
    }

    /// Changes the group with `key` and sends the groups to the build.
    fn edit(
        &mut self,
        key: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut CustomModBlockView),
    ) {
        if let Some(index) = self.index_of(key) {
            change(&mut self.blocks[index].view);
            self.commit(cx);
        }
    }

    fn commit(&mut self, cx: &mut Context<Self>) {
        if let Some((_, config_set)) = self.scope {
            let send = GroupsSend {
                config_set,
                groups: save_groups(&self.views()),
            };
            self.outbox.send(send, &self.session, send_groups, cx);
        }
        self.name_fields(cx);
        self.refresh_preview(cx);
        cx.notify();
    }

    fn add_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = new_group(format!("Group {}", self.blocks.len() + 1));
        let block = self.new_block(view, window, cx);
        self.blocks.push(block);
        self.commit(cx);
    }

    fn remove_group(&mut self, key: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(key) else {
            return;
        };
        self.blocks.remove(index);
        self.hovered = None;
        if self.blocks.is_empty() {
            let block = self.new_block(default_group(), window, cx);
            self.blocks.push(block);
        }
        self.commit(cx);
    }

    fn set_enabled(&mut self, key: usize, enabled: bool, cx: &mut Context<Self>) {
        self.edit(key, cx, |view| view.enabled = enabled);
    }

    /// Adds `modifier` as a new line of the group with `key`.
    fn append(&mut self, key: usize, modifier: &str, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(key) else {
            return;
        };
        let block = &mut self.blocks[index];
        append_line(&mut block.view.text, modifier);
        let text = block.view.text.clone();
        block.area.update(cx, |area, cx| area.set_text(text, cx));
        self.commit(cx);
        self.check_lines(cx);
        self.color_lines(cx);
    }

    fn resize(&mut self, key: usize, height: Pixels, cx: &mut Context<Self>) {
        if let Some(index) = self.index_of(key) {
            self.blocks[index].height = height.clamp(px(40.), px(600.));
            cx.notify();
        }
    }

    /// Checks the lines that have no result yet with the mod parser of the game.
    fn check_lines(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.game else {
            return;
        };
        let texts: Vec<String> = self.blocks.iter().map(|b| b.view.text.clone()).collect();
        let missing = self.lines.missing(game, texts.iter().map(String::as_str));
        if missing.is_empty() {
            return;
        }
        let check = cx.background_executor().spawn(async move {
            let results = pob_build::check_custom_mod_lines(game, &missing);
            (missing, results)
        });
        cx.spawn(async move |this, cx| {
            let (lines, results) = check.await;
            let _ = this.update(cx, |this, cx| {
                this.lines.store(game, lines, &results);
                this.color_lines(cx);
            });
        })
        .detach();
    }

    fn color_lines(&self, cx: &mut Context<Self>) {
        for block in &self.blocks {
            let spans = self
                .lines
                .spans(&block.view.text, colors::stat_negative())
                .into_iter()
                .map(|(range, color)| ColorSpan::new(range, color))
                .collect();
            block
                .area
                .update(cx, |area, cx| area.set_color_spans(spans, cx));
        }
    }

    fn set_hovered(&mut self, key: usize, hovered: bool, cx: &mut Context<Self>) {
        let index = self.index_of(key);
        if hovered {
            self.hovered = index;
        } else if self.hovered == index {
            self.hovered = None;
        }
        self.refresh_preview(cx);
        cx.notify();
    }

    /// Calculates the stat change of a click on the hovered enable check box. A group without
    /// modifiers has none.
    pub(super) fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let shows_diffs = self
            .session
            .read(cx)
            .build()
            .is_none_or(|build| build.view_state.show_item_stat_differences);
        let target = self.hovered.filter(|_| shows_diffs).and_then(|index| {
            let view = &self.blocks.get(index)?.view;
            (!view.text.trim().is_empty()).then_some(PreviewTarget::Group(index, !view.enabled))
        });
        let session = self.session.clone();
        self.preview
            .update(cx, |preview, cx| preview.update(target, &session, cx));
    }

    /// Ends the hover when another tab opens.
    pub(super) fn leave(&mut self, cx: &mut Context<Self>) {
        self.hovered = None;
        self.refresh_preview(cx);
    }

    fn open_browser(&mut self, key: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.game else {
            return;
        };
        let browser = cx.new(|cx| ModBrowser::new(&self.session, game, window, cx));
        let subscription = cx.subscribe(&browser, move |this, _, event, cx| {
            if let ModBrowserEvent::Add(modifier) = event {
                this.append(key, modifier, cx);
            }
            this.browser = None;
            cx.notify();
        });
        self.browser = Some(OpenBrowser {
            key,
            browser,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Whether the Mod Browser is open.
    pub(super) const fn is_browser_open(&self) -> bool {
        self.browser.is_some()
    }

    /// The Mod Browser, for the modal layer of the shell.
    pub(super) fn render_browser(&self) -> Option<AnyElement> {
        self.browser
            .as_ref()
            .filter(|open| self.index_of(open.key).is_some())
            .map(|open| open.browser.clone().into_any_element())
    }
}
