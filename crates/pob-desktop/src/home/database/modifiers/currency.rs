//! The row of orbs whose new modifiers have a minimum level, for the odds of modifiers.

use std::sync::Arc;

use gpui::{
    Context, Div, Entity, FontWeight, Image, ImageFormat, ObjectFit, Render, Role, SharedString,
    Stateful, Toggled, Window, div, img, prelude::*, px,
};
use pob_core::Game;
use pob_data_gen::game_data::TieredCurrencyDef;
use pob_session::{BuildSession, SessionError};
use rubigo::{FocusableRow, Theme, Tooltip};

use super::super::DatabasePage;
use crate::assets::item_art::{ItemArtCache, base_art_path, item_art_cache, item_art_manifest};
use crate::widgets::form::view_switch::button_frame;
use crate::widgets::form::{labeled, muted};

/// The size of the art of an orb.
const ART_SIZE: f32 = 36.;
/// The height of the numeral of an orb, with its dark edge.
const NUMERAL_HEIGHT: f32 = 13.;
/// The orbs in the order in which a player uses them on an item. The client has another order.
const ORDER: [&str; 5] = [
    "CurrencyUpgradeToMagic",
    "CurrencyAddModToMagic",
    "CurrencyUpgradeMagicToRare",
    "CurrencyAddModToRare",
    "CurrencyRerollRare",
];

/// A currency whose new modifiers have a minimum level.
pub(in crate::home::database) struct CurrencyChoice {
    currency: TieredCurrencyDef,
    art: Option<SharedString>,
    numeral: Arc<Image>,
}

impl CurrencyChoice {
    /// The choices of `game`. Empty for a game without such a currency.
    pub(in crate::home::database) fn read(
        session: &BuildSession,
        game: Game,
    ) -> Result<Vec<Self>, SessionError> {
        let manifest = item_art_manifest(session, game);
        let mut choices: Vec<Self> = session
            .tiered_currency(game)?
            .into_iter()
            .map(|currency| Self {
                art: manifest
                    .as_deref()
                    .and_then(|manifest| base_art_path(manifest, &currency.base_id)),
                numeral: numeral(currency.tier),
                currency,
            })
            .collect();
        choices.sort_by_key(|choice| {
            let place = ORDER.iter().position(|orb| *orb == choice.orb());
            (place.unwrap_or(ORDER.len()), choice.currency.tier)
        });
        Ok(choices)
    }

    /// The name that the Greater and the Perfect orb share, for example `CurrencyAddModToRare`.
    fn orb(&self) -> &str {
        let id = self.currency.base_id.as_str();
        let name = id.rsplit('/').next().unwrap_or(id);
        name.trim_end_matches(|digit: char| digit.is_ascii_digit())
    }
}

/// The Roman numeral of `tier`, as the game draws it on an orb: white with a dark edge. The fonts
/// of the app have no serifs.
fn numeral(tier: u32) -> Arc<Image> {
    let stems = (0..tier).map(|_| "h4v1.5h-1v7h1v1.5h-4v-1.5h1v-7h-1zm4 0");
    let stems: String = std::iter::once("M0 0").chain(stems).collect();
    let width = tier * 4 + 3;
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{NUMERAL_HEIGHT}' \
         viewBox='-1.5 -1.5 {width} {NUMERAL_HEIGHT}'>\
         <path d='{stems}' stroke='#000' stroke-width='3' stroke-linejoin='round'/>\
         <path d='{stems}' fill='#fff'/></svg>"
    );
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
}

/// The row of orbs, of which the player can select one.
pub(super) struct CurrencyRow {
    choices: Vec<CurrencyChoice>,
    selected: Option<usize>,
    art_cache: Entity<ItemArtCache>,
}

impl CurrencyRow {
    /// The row of `choices`. `None` without choices.
    pub(super) fn new(
        choices: Vec<CurrencyChoice>,
        cx: &mut Context<DatabasePage>,
    ) -> Option<Self> {
        (!choices.is_empty()).then(|| Self {
            choices,
            selected: None,
            art_cache: item_art_cache(cx),
        })
    }

    /// The selected orb. `None` for a currency without a minimum level.
    pub(super) fn selected(&self) -> Option<&TieredCurrencyDef> {
        Some(&self.choices.get(self.selected?)?.currency)
    }

    /// Selects the orb `index`, or no orb when it is the selected one.
    pub(super) fn toggle(&mut self, index: usize) {
        self.selected = (self.selected != Some(index)).then_some(index);
    }

    /// The orbs, with the Greater and the Perfect one of each in a frame.
    pub(super) fn render(&self, cx: &Context<DatabasePage>) -> Div {
        let theme = Theme::get(cx);
        let orbs: Vec<(usize, &CurrencyChoice)> = self.choices.iter().enumerate().collect();
        let pairs = orbs.chunk_by(|(_, a), (_, b)| a.orb() == b.orb());
        let row = div()
            .flex()
            .flex_wrap()
            .gap(theme.space.sm)
            .children(pairs.map(|pair| {
                button_frame(cx).children(pair.iter().map(|(index, orb)| self.orb(*index, orb, cx)))
            }));
        let label = self.selected().map_or_else(
            || "Currency".to_owned(),
            |currency| format!("Currency: {}", currency.name),
        );
        labeled(label, row, cx)
    }

    /// The button of the orb `index`.
    fn orb(
        &self,
        index: usize,
        choice: &CurrencyChoice,
        cx: &Context<DatabasePage>,
    ) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let is_selected = self.selected == Some(index);
        let art = choice.art.clone().map(|art| {
            img(art)
                .image_cache(&self.art_cache)
                .size(px(ART_SIZE))
                .object_fit(ObjectFit::Contain)
        });
        let numeral = img(Arc::clone(&choice.numeral))
            .absolute()
            .right(px(1.))
            .bottom(px(1.))
            .h(px(NUMERAL_HEIGHT));
        let currency = choice.currency.clone();
        div()
            .id(("database-currency", index))
            .debug_selector(move || format!("database-currency-{index}"))
            .role(Role::Button)
            .aria_label(currency.name.clone())
            .aria_toggled(Toggled::from(is_selected))
            .focusable_row(theme)
            .relative()
            .size(px(ART_SIZE + 6.))
            .p(px(2.))
            .rounded(theme.border.radius)
            .border(theme.border.width)
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .hover(|style| style.bg(theme.colors.raised))
            .when(is_selected, |orb| {
                orb.bg(theme.colors.selection_fill)
                    .border_color(theme.colors.accent)
            })
            .children(art)
            .child(numeral)
            .tooltip(move |_, cx| cx.new(|_| OrbTooltip(currency.clone())).into())
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_currency(index, cx)))
    }
}

/// What an orb does and which modifiers it excludes.
struct OrbTooltip(TieredCurrencyDef);

impl Render for OrbTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let orb = &self.0;
        let level = orb.min_modifier_level;
        Tooltip::new()
            .font_family(Theme::get(cx).text.game_family.clone())
            .max_w(px(320.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(orb.name.clone()),
            )
            .child(orb.description.clone())
            .child(format!("Minimum modifier level: {level}"))
            .child(muted(
                "A modifier without such a tier can still roll its best tier.",
                cx,
            ))
    }
}
