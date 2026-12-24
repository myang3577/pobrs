//! The Craft Item dialog of upstream `ItemsTab` (`ItemsTabClass:CraftItem`): Rarity (with Name for
//! rare and unique items), Type, and Base, then Create or Cancel. Create shows the new item as the
//! display item, and opens the text of a new unique or relic for an edit.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext, Context, Div, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window, div, px,
};
use pob_build::BaseItemOption;
use pob_core::Game;
use pob_session::SessionError;
use pob_session::views::items::crafting::craft_item::{
    CraftChoice, CraftRarity, base_type, base_types, bases_of_type, chosen_entry,
    crafted_item_text, needs_text_edit,
};
use rubigo::{OptionIcon, SelectEntry, SelectOption, TextInput, TextInputEvent, Theme};

use super::{
    EditingDialog, ItemDialogEvent, apply_edit, cancel_button, dialog_error, footer_button, load,
};
use crate::assets::item_art::{base_art_path, item_art_cache, item_art_manifest};
use crate::session::SessionController;
use crate::tabs::items::hover::tagged;
use crate::tabs::items::select::choice::{self, Choice};

/// Width of the dialog.
const WIDTH: f32 = 480.;
/// Width of the label column.
const LABEL_WIDTH: f32 = 46.;
/// Width of the rarity drop-down.
const RARITY_WIDTH: f32 = 100.;

/// The Craft Item dialog.
pub struct CraftItemDialog {
    session: Entity<SessionController>,
    game: Game,
    bases: Vec<BaseItemOption>,
    load_error: Option<String>,
    /// The choices of the dialog, which the Gear page keeps for the next item.
    kept: Rc<RefCell<CraftChoice>>,
    draft: CraftChoice,
    rarity: Choice<CraftRarity>,
    item_type: Choice<String>,
    base: Choice<String>,
    name: Entity<TextInput>,
    saving: bool,
    _load: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ItemDialogEvent> for CraftItemDialog {}

impl EditingDialog for CraftItemDialog {
    fn saving(&mut self) -> &mut bool {
        &mut self.saving
    }
}

impl CraftItemDialog {
    /// The dialog of the active game of `session`, which starts from the choices of `kept`.
    pub fn new(
        session: Entity<SessionController>,
        kept: Rc<RefCell<CraftChoice>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = session.read(cx).active_game();
        let draft = kept.borrow().clone();
        let (rarity, rarity_sub) = Choice::new(
            choice::select("craft-rarity", "Rarity", cx),
            |d: &Self| Some(&d.rarity),
            |d: &mut Self, rarity, cx| {
                d.draft.rarity = rarity;
                d.refresh(cx);
            },
            cx,
        );
        let (item_type, type_sub) = Choice::new(
            choice::select("craft-type", "Type", cx),
            |d: &Self| Some(&d.item_type),
            |d: &mut Self, item_type, cx| {
                d.draft.item_type = item_type;
                d.draft.base.clear();
                d.refresh(cx);
            },
            cx,
        );
        let art_cache = item_art_cache(cx);
        let (base, base_sub) = Choice::new(
            choice::select_with(
                "craft-base",
                "Base",
                |select, _| select.image_cache(art_cache),
                cx,
            ),
            |d: &Self| Some(&d.base),
            |d: &mut Self, base, cx| {
                d.draft.base = base;
                d.refresh(cx);
            },
            cx,
        );
        let name = cx.new(|cx| {
            let mut input = TextInput::new(window, cx)
                .placeholder("Name")
                .aria_label("Name");
            input.set_text(draft.name.clone(), cx);
            input
        });
        let name_sub = cx.subscribe(&name, |d: &mut Self, input, event, cx| {
            if *event == TextInputEvent::Change {
                d.draft.name = input.read(cx).text().to_string();
            }
        });
        let load = load(
            &session,
            move |session| session.list_base_items(game),
            Self::loaded,
            cx,
        );
        let mut dialog = Self {
            session,
            game,
            bases: Vec::new(),
            load_error: None,
            kept,
            draft,
            rarity,
            item_type,
            base,
            name,
            saving: false,
            _load: load,
            _subscriptions: vec![rarity_sub, type_sub, base_sub, name_sub],
        };
        dialog.refresh(cx);
        dialog
    }

    /// The choices that the dialog shows.
    #[must_use]
    pub const fn choice(&self) -> &CraftChoice {
        &self.draft
    }

    fn loaded(
        &mut self,
        result: Result<Vec<BaseItemOption>, SessionError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(bases) => self.bases = bases,
            Err(error) => self.load_error = Some(error.to_string()),
        }
        self.refresh(cx);
    }

    /// The chosen base, if the list has one.
    fn chosen_base(&self) -> Option<&BaseItemOption> {
        let types = base_types(&self.bases);
        let item_type = chosen_entry(&types, &self.draft.item_type)?;
        let bases = bases_of_type(&self.bases, item_type, self.game);
        bases
            .iter()
            .find(|base| base.label == self.draft.base)
            .or_else(|| bases.first())
            .copied()
    }

    /// Shows the current choices.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let rarities = CraftRarity::ALL
            .iter()
            .map(|rarity| (rarity.label().to_owned(), *rarity))
            .collect();
        self.rarity
            .set(rarities, Some(&self.draft.rarity), self.saving, cx);
        let types = base_types(&self.bases);
        let item_type = chosen_entry(&types, &self.draft.item_type).cloned();
        let type_options = types
            .iter()
            .map(|entry| (entry.clone(), entry.clone()))
            .collect();
        self.item_type
            .set(type_options, item_type.as_ref(), self.saving, cx);
        let base = self.chosen_base().map(|base| base.label.clone());
        let manifest = item_art_manifest(self.session.read(cx).build_session(), self.game);
        let base_options = item_type
            .as_deref()
            .map_or_else(Vec::new, |item_type| {
                bases_of_type(&self.bases, item_type, self.game)
            })
            .into_iter()
            .map(|base| {
                let mut option = SelectOption::new(base.label.clone());
                if self.game == Game::Poe2 {
                    option.search_text = Some(base.search_text.clone().into());
                }
                option.icon = manifest
                    .as_deref()
                    .zip(base.base_id.as_deref())
                    .and_then(|(manifest, base_id)| base_art_path(manifest, base_id))
                    .map(OptionIcon::Asset);
                (SelectEntry::Option(option), base.label.clone())
            })
            .collect();
        self.base
            .set_entries(base_options, base.as_ref(), self.saving, cx);
        cx.notify();
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.chosen_base().cloned() else {
            return;
        };
        let rarity = self.draft.rarity;
        let raw = crafted_item_text(self.game, &base, rarity, &self.draft.name);
        *self.kept.borrow_mut() = CraftChoice {
            name: String::new(),
            item_type: base_type(&base),
            base: base.label.clone(),
            rarity,
        };
        let done = if needs_text_edit(self.game, &base, rarity) {
            ItemDialogEvent::OpenedForTextEdit
        } else {
            ItemDialogEvent::Opened
        };
        let session = self.session.clone();
        apply_edit(
            self,
            &session,
            move |session| session.open_item_text(&raw),
            done,
            cx,
        );
    }

    /// A row of the field grid: `label`, right-aligned, and `control`.
    fn field(label: &'static str, control: impl IntoElement, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(
                div()
                    .flex_none()
                    .w(px(LABEL_WIDTH))
                    .flex()
                    .justify_end()
                    .text_color(Theme::get(cx).colors.text_muted)
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_1()
                    .min_w_0()
                    .child(control),
            )
    }
}

impl Render for CraftItemDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rarity_row = div().flex().items_center().gap(px(8.)).flex_1().child(
            div()
                .flex_none()
                .w(px(RARITY_WIDTH))
                .child(self.rarity.tagged(cx)),
        );
        if self.draft.rarity.has_title() {
            rarity_row = rarity_row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(tagged("craft-name".to_owned(), self.name.clone())),
            );
        }
        let fields = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(Self::field("Rarity:", rarity_row, cx))
            .child(Self::field(
                "Type:",
                div().flex_1().child(self.item_type.tagged(cx)),
                cx,
            ))
            .child(Self::field(
                "Base:",
                div().flex_1().child(self.base.tagged(cx)),
                cx,
            ));
        let no_base = self.chosen_base().is_none();
        let dialog = cx.entity().downgrade();
        let actions = div()
            .flex()
            .justify_center()
            .gap(px(8.))
            .child(footer_button(
                "craft-create",
                "Create",
                self.saving || no_base,
                move |_, cx| {
                    let _ = dialog.update(cx, Self::create);
                },
            ))
            .child(cancel_button("craft-cancel", cx));
        let entity = cx.weak_entity();
        rubigo::Modal::new("craft-item-dialog", "Craft item")
            .w(px(WIDTH))
            .close_button(false)
            .on_close(move |_, cx| {
                let _ = entity.update(cx, |_, cx| cx.emit(ItemDialogEvent::Closed));
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(fields)
                    .children(dialog_error(self.load_error.as_deref()))
                    .child(actions),
            )
    }
}
