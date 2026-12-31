//! The level and the quality of the gem that shows.

pub(super) mod levels;

use gpui::{AnyElement, App, Context, Entity, Subscription, Task, Window, div, prelude::*, px};
use pob_build::GemPick;
use pob_core::Game;
use pob_session::database::{GemCard, MinionStats};
use rubigo::{NumberField, NumberFieldEvent};

use super::DatabasePage;
use crate::widgets::form::labeled;
use crate::widgets::gem_tooltip::{GemTooltipArt, GemTooltipCard, GemTooltipState};

/// The highest quality that the user can set.
const MAX_QUALITY: f64 = 100.;

/// The tooltip of a gem, and the fields for its level and quality.
pub(in crate::home::database) struct GemControls {
    game: Game,
    gem: GemCard,
    art: Option<GemTooltipArt>,
    level: Entity<NumberField>,
    quality: Entity<NumberField>,
    tooltip: GemTooltipState,
    pub(in crate::home::database) minions: Vec<MinionStats>,
    pub(in crate::home::database) shows_minions: bool,
    task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

/// The value of a field as a level or a quality.
pub(in crate::home::database) fn whole(field: &Entity<NumberField>, cx: &App) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the fields take whole numbers in a small range"
    )]
    let value = field.read(cx).value().unwrap_or_default() as u32;
    value
}

impl GemControls {
    pub(in crate::home::database) fn new(
        gem: &GemCard,
        art: Option<GemTooltipArt>,
        game: Game,
        window: &mut Window,
        cx: &mut Context<DatabasePage>,
    ) -> Self {
        let mut field = |value: f64, (min, max): (f64, f64), label: &'static str| {
            cx.new(|cx| {
                NumberField::new(Some(value), window, cx)
                    .integer()
                    .range(min, max)
                    .step_buttons()
                    .aria_label(label, cx)
            })
        };
        let max_level = f64::from(gem.max_level);
        let level = field(f64::from(gem.level), (1., max_level), "Gem level");
        let quality = field(0., (0., MAX_QUALITY), "Gem quality");
        let follow = |page: &mut DatabasePage,
                      _: Entity<NumberField>,
                      _: &NumberFieldEvent,
                      cx: &mut Context<DatabasePage>| page.reload_gem(cx);
        let subscriptions = [cx.subscribe(&level, follow), cx.subscribe(&quality, follow)];
        Self {
            game,
            tooltip: GemTooltipState::Ready(gem.preview.tooltip.clone()),
            minions: gem.preview.minions.clone(),
            shows_minions: true,
            gem: gem.clone(),
            art,
            level,
            quality,
            task: None,
            _subscriptions: subscriptions,
        }
    }

    /// The fields and the tooltip.
    pub(in crate::home::database) fn render(&self, cx: &App) -> AnyElement {
        let field = |field: &Entity<NumberField>| div().w(px(96.)).child(field.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .when(self.gem.max_level > 1, |fields| {
                        fields.child(labeled(
                            "Level",
                            field(&self.level).debug_selector(|| "database-gem-level".to_owned()),
                            cx,
                        ))
                    })
                    .child(labeled("Quality", field(&self.quality), cx)),
            )
            .child(
                GemTooltipCard::new(self.gem.name.clone(), self.tooltip.clone())
                    .framed()
                    .art(self.art.clone()),
            )
            .into_any_element()
    }
}

impl DatabasePage {
    /// Shows the gem at the level and the quality of the fields.
    fn reload_gem(&mut self, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let Some(controls) = self.entry_mut().and_then(|view| view.gem.as_mut()) else {
            return;
        };
        let (level, quality) = (whole(&controls.level, cx), whole(&controls.quality, cx));
        let (game, gem) = (controls.game, controls.gem.clone());
        let request = session.read(cx).query(
            move |session| {
                let pick = GemPick {
                    name: &gem.name,
                    gem_id: Some(&gem.gem_id),
                    skill_id: Some(&gem.skill_id),
                };
                session.database_gem_preview(game, &pick, level, quality)
            },
            cx,
        );
        controls.task = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(controls) = this.entry_mut().and_then(|view| view.gem.as_mut()) {
                    controls.tooltip = match result {
                        Ok(preview) => {
                            controls.minions = preview.minions;
                            GemTooltipState::Ready(preview.tooltip)
                        }
                        Err(error) => {
                            controls.minions.clear();
                            GemTooltipState::Error(error.to_string())
                        }
                    };
                    cx.notify();
                }
            });
        }));
    }
}
