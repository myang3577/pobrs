//! The rule of each trigger (`configTable`).

mod gems;
mod items;

use super::TriggerContext;
use super::engine::Rule;
use super::sources::{Candidate, granted_trigger};
use crate::calc::output::Poe1CalcOutput;
use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

use super::super::super::skill::MainSkill;

/// How to calculate a trigger.
pub(super) enum Handler<'h> {
    Rule(Box<Rule<'h>>),
    WhileChanneling,
    Focus,
    Snipe,
    /// A condition of the trigger does not hold, so nothing triggers the skill. The text tells
    /// why (`infoMessage`).
    Untriggered(&'static str),
    /// The skill cannot be used, for the reason (`disableReason`).
    Disabled(&'static str),
}

impl<'h> From<Rule<'h>> for Handler<'h> {
    fn from(rule: Rule<'h>) -> Self {
        Self::Rule(Box::new(rule))
    }
}

/// Finds the handler of the skill by its id, its name, the name of the support gem that triggers
/// it, or the name of the item that grants it.
pub(super) fn find<'h>(
    ctx: &'h TriggerContext<'_, '_>,
    out: &mut Poe1CalcOutput,
) -> Option<Handler<'h>> {
    let name = |name: &str| name.to_lowercase();
    let support = ctx.skill.trigger_support().map(|s| name(&s.skill.name));
    let base = support.as_deref().map(|support| {
        support
            .strip_prefix("awakened ")
            .unwrap_or(support)
            .to_owned()
    });
    let keys = [
        Some(ctx.skill.skill.id.clone()),
        Some(name(&ctx.skill.skill.name)),
        support,
        base,
        item_name(ctx).map(|item| name(&item)),
    ];
    keys.into_iter().flatten().find_map(|key| {
        let handler = gems::handler(ctx, &key, out);
        handler.or_else(|| items::handler(ctx, &key))
    })
}

/// Finds the rule of the skill of a minion: the attacks of the player trigger the Nova of a Holy
/// Relic.
pub(super) fn find_for_minion<'h>(ctx: &TriggerContext<'_, '_>) -> Option<Rule<'h>> {
    is_named(ctx.skill, "Nova")
        .then(|| Rule::by_skill(|c| c.has_type("Attack")).trigger_named("Summon Holy Relic"))
}

/// Name of the item or skill that triggers a skill (`getUniqueItemTriggerName`).
fn item_name(ctx: &TriggerContext<'_, '_>) -> Option<String> {
    if !is_triggered(ctx) {
        return None;
    }
    if let Some(name) = text_data(ctx.db, ctx.cfg, "triggerSource") {
        return Some(name);
    }
    // `Item:<id>:<name>, <base>`
    let source = ctx.skill.group()?.source.as_deref()?;
    let (_, name) = source.split_once(':')?.1.split_once(':')?;
    let (name, _) = name.rsplit_once(',')?;
    Some(name.to_owned())
}

fn is_triggered(ctx: &TriggerContext<'_, '_>) -> bool {
    ["Triggered", "InbuiltTrigger"]
        .iter()
        .any(|name| ctx.skill.has_type(name))
        || ctx.data_flag("triggered")
        || ctx.data_flag("triggeredByUnique")
        || granted_trigger(ctx.env, ctx.skill).is_some()
}

fn text_data(db: &ModDB<'_>, cfg: &EvalConfig, key: &str) -> Option<String> {
    crate::calc::modlib::skill_data_text(db as &dyn ModStore, cfg, key)
}

/// Whether the player hits with the skill.
fn hits(candidate: &Candidate<'_>) -> bool {
    candidate.has_type("Damage") || candidate.has_type("Attack")
}

fn attacks(candidate: &Candidate<'_>) -> bool {
    candidate.has_type("Melee") || candidate.has_type("Attack")
}

fn is_named(skill: &MainSkill<'_>, name: &str) -> bool {
    skill.skill.name == name
}
