//! The main skill panel: the gem of the skill and its supports.

use gpui::{AnyElement, Context, Div, FontWeight, Window, div, prelude::*, px};
use pob_session::BuildView;
use pob_session::views::skill_views::GemView;
use rubigo::Theme;

use super::parts::{go, note, panel};
use super::{OverviewEvent, OverviewTab};
use crate::assets::item_art::{base_art_path, item_art_manifest, render_item_art_thumb};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::rail::Page;
use crate::tabs::TabId;
use crate::widgets::colors::gem_color;

const SKILL_ART: f32 = 48.;
const SUPPORT_ART: f32 = 22.;

/// A gem of the main skill group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Gem {
    pub(super) name: String,
    pub(super) level: Option<u32>,
    pub(super) quality: Option<u32>,
    enabled: bool,
    base_id: Option<String>,
    color: Option<String>,
}

impl Gem {
    fn of(gem: &GemView) -> Self {
        Self {
            name: gem.name_spec.clone(),
            level: gem.level,
            quality: gem.quality,
            enabled: gem.enabled,
            base_id: gem.base_id.clone(),
            color: gem.color.clone(),
        }
    }

    /// The level and the quality, for example `21/20`.
    fn numbers(&self) -> Option<String> {
        let level = self.level?;
        Some(
            self.quality
                .filter(|quality| *quality > 0)
                .map_or_else(|| level.to_string(), |quality| format!("{level}/{quality}")),
        )
    }
}

/// The main skill of the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MainSkill {
    /// The index of its socket group.
    group: usize,
    pub(super) name: String,
    /// The gem of the skill. `None` when the skill has none in the group.
    pub(super) gem: Option<Gem>,
    pub(super) slot: Option<String>,
    pub(super) supports: Vec<Gem>,
}

impl MainSkill {
    /// `None` when the build has no skill.
    pub(super) fn of(build: &BuildView) -> Option<Self> {
        let index = build.main_group_index()?;
        let group = &build.skills[index];
        let active = usize::try_from(group.main_active_skill).ok()?.max(1) - 1;
        let gem = group
            .active_skill_gems
            .get(active)
            .and_then(|gem| group.gems.get(*gem))
            // Without game data the group does not know its active skills.
            .or_else(|| group.gems.iter().find(|gem| !gem.is_support));
        let name = group
            .active_skills
            .get(active)
            .cloned()
            .or_else(|| gem.map(|gem| gem.name_spec.clone()))
            .unwrap_or_else(|| group.display_label.clone());
        Some(Self {
            group: index,
            name,
            gem: gem.map(Gem::of),
            slot: group.slot.clone(),
            supports: group
                .gems
                .iter()
                .filter(|gem| gem.is_support)
                .map(Gem::of)
                .collect(),
        })
    }

    /// The level, the quality, and the slot of the skill.
    pub(super) fn detail(&self) -> String {
        let gem = self.gem.as_ref();
        let level = gem
            .and_then(|gem| gem.level)
            .map(|level| format!("level {level}"));
        let quality = gem
            .and_then(|gem| gem.quality)
            .filter(|quality| *quality > 0)
            .map(|quality| format!("quality {quality}"));
        let slot = self.slot.as_ref().map(|slot| format!("in {slot}"));
        let parts: Vec<String> = [level, quality, slot].into_iter().flatten().collect();
        super::capitalized(&parts.join(", "))
    }
}

impl OverviewTab {
    /// The art of `gem` in a box of `size`.
    fn gem_art(&self, gem: &Gem, size: f32, window: &Window, cx: &mut Context<Self>) -> Div {
        let session = self.session.read(cx);
        let art = gem
            .base_id
            .as_ref()
            .zip(item_art_manifest(
                session.build_session(),
                session.active_game(),
            ))
            .and_then(|(base, manifest)| base_art_path(&manifest, base))
            .and_then(|path| render_item_art_thumb(&path, size, window, cx));
        div().flex_none().size(px(size)).children(art)
    }

    fn render_support(&self, gem: &Gem, window: &Window, cx: &mut Context<Self>) -> Div {
        let art = self.gem_art(gem, SUPPORT_ART, window, cx);
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_none()
            .max_w_full()
            .items_center()
            .gap(px(6.))
            .pl(px(5.))
            .pr(px(9.))
            .py(px(2.))
            .rounded(px(6.))
            .bg(theme.colors.raised)
            .when(!gem.enabled, |chip| chip.opacity(0.5))
            .child(art)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(gem_color(gem.color.as_deref(), theme.colors.text))
                    .child(gem.name.clone()),
            )
            .children(gem.numbers().map(|numbers| {
                div()
                    .flex_none()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(numbers)
            }))
    }

    pub(super) fn render_main_skill(
        &self,
        skill: Option<&MainSkill>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = Page::Tab(TabId::Skills);
        let target = skill.map_or(SwitcherTarget::Page(page), |skill| {
            SwitcherTarget::SkillGroup(skill.group)
        });
        let panel = panel("Main skill", page.icon(), page.hue()).action(go(
            "overview-open-skill",
            "Open skills",
            page.icon(),
            OverviewEvent::Open(target),
            cx,
        ));
        let Some(skill) = skill else {
            return panel
                .child(note("The build has no skill.", Theme::get(cx)))
                .into_any_element();
        };
        let art = skill
            .gem
            .as_ref()
            .map(|gem| self.gem_art(gem, SKILL_ART, window, cx));
        let supports: Vec<Div> = skill
            .supports
            .iter()
            .map(|gem| self.render_support(gem, window, cx))
            .collect();
        let theme = Theme::get(cx);
        let detail = skill.detail();
        panel
            .child(
                div()
                    .debug_selector(|| "overview-main-skill".to_owned())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .children(art)
                            .child(
                                div()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(skill.name.clone()),
                                    )
                                    .when(!detail.is_empty(), |text| {
                                        text.child(note(detail, theme))
                                    }),
                            ),
                    )
                    .when(!supports.is_empty(), |body| {
                        body.child(div().flex().flex_wrap().gap(px(6.)).children(supports))
                    }),
            )
            .into_any_element()
    }
}
