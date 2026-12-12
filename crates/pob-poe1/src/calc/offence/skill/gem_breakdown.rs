//! Sources of the main skill's gem level and quality.

use pob_core::breakdown::Breakdowns;

use super::{MainSkill, SkillState, support_gem_bonuses};
use crate::calc::{breakdown::calcs::defence::gem, setup::Env};

impl MainSkill<'_> {
    /// Records the sources of the main skill's gem level and quality.
    pub(in crate::calc::offence) fn record_gem_sources(
        &self,
        env: &Env<'_>,
        breakdowns: &mut Breakdowns,
        (level, quality): (u32, u32),
    ) {
        let socketing = env.socketing();
        let socket = self.group.zip(self.gem).and_then(|(group, gem)| {
            let index = group.gems.iter().position(|spec| std::ptr::eq(spec, gem))?;
            Some((group, index))
        });
        // A disabled skill has no modifiers (`skillModList`), so each source is 0.
        let disabled = self.state == SkillState::Disabled;
        let socket = socket.filter(|_| !disabled);
        let sources = |key| {
            socket.map_or((0.0, 0.0), |socket| {
                socketing.gem_property_sources(socket, self.skill, key)
            })
        };
        let socket_quality = socket.map_or(0, |socket| {
            socketing.gem_values(socket, self.skill).socket_quality
        });
        let (support_level, support_quality) =
            if disabled || self.group.is_none_or(|group| group.source.is_some()) {
                (0, 0)
            } else {
                support_gem_bonuses(env, &self.supports, &self.config())
            };
        let (base_level, base_quality) = if disabled {
            (0, 0)
        } else {
            self.own_level_quality
        };
        gem::level(
            breakdowns,
            base_level,
            sources("level"),
            support_level,
            level,
        );
        gem::quality(
            breakdowns,
            base_quality,
            sources("quality"),
            (support_quality, socket_quality),
            quality,
        );
    }
}
