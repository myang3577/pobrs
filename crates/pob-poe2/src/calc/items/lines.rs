//! Item wording that needs the item context, read here for the calculation.

use pob_core::mod_db::{Mod, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::gear::Locals;
use super::local_mods::{is_local_item_mod, needs_hand_condition};
use super::runes::{self, RuneScaling};
use super::{ItemContext, allocated_name, slot_tags};
use crate::calc::setup::Env;
use crate::item::{Item, LineFlag, ModLine};
use crate::mod_parser::{ModParser, ParseResult};

/// Parses a line that ends in ` per Socket filled` and scales its values by `sockets`.
///
/// Returns `None` when the line has another wording.
pub(super) fn parse_per_socket(
    line: &str,
    source: &str,
    sockets: u32,
    parser: &ModParser,
) -> Option<ParseResult> {
    let stem = line.trim().strip_suffix(" per Socket filled")?;
    let mut result = parser.parse_mod_with_source(stem, source);
    // Upstream keeps the socket multiplier of an enemy modifier unresolved, so the line adds
    // nothing for these mods.
    result.mods.retain(|m| m.name != "EnemyModifier");
    let count = f64::from(sockets);
    for m in &mut result.mods {
        if let ModValue::Number(n) = &mut m.value {
            *n *= count;
        }
    }
    Some(result)
}

/// The body of a `Bonded:` rune line. Only rune lines are Bonded: upstream has no modifier syntax
/// for `Bonded:` (`Item.lua:1193-1197`).
pub(super) fn bonded_body<'a>(line: &ModLine, text: &'a str) -> Option<&'a str> {
    let trimmed = text.trim();
    line.has(LineFlag::Rune)
        .then(|| {
            trimmed
                .strip_prefix("Bonded: ")
                .or_else(|| trimmed.strip_prefix("bonded: "))
        })
        .flatten()
}

pub(super) fn apply_item_lines(
    env: &mut Env,
    ctx: &ItemContext,
    (data, base): (&GameDataBundle, Option<&BaseItemDef>),
    source_item: &Item,
    locals: &mut Locals,
    bonded_lines: &mut Vec<(String, String, f64)>,
) {
    let scaling = RuneScaling::new(source_item, base.map(|base| (base, data)));
    let mut lines = scaling.lines(source_item);
    lines.retain(|line| !line.has(LineFlag::Disabled));
    let idols_are_bonded = lines
        .iter()
        .any(|line| runes::unlocks_other_idols(&line.line));
    for line in lines {
        let count = source_item.line_variant_count(line);
        if count == 0 {
            continue;
        }
        let text = scaling.line_text(line);
        if text.trim().eq_ignore_ascii_case("Reflects opposite Ring") {
            continue;
        }
        let scale = scaling.mod_scale(line);
        for _ in 0..count {
            apply_resolved_line(
                env,
                ctx,
                data,
                line,
                &text,
                idols_are_bonded,
                locals,
                scale,
                bonded_lines,
            );
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Applies one resolved item line to the environment or defers it as a bonded line."
)]
fn apply_resolved_line(
    env: &mut Env,
    ctx: &ItemContext,
    data: &GameDataBundle,
    line: &ModLine,
    text: &str,
    idols_are_bonded: bool,
    locals: &mut Locals,
    scale: f64,
    bonded_lines: &mut Vec<(String, String, f64)>,
) {
    let is_idol = line.augment_kind.as_deref() == Some("Idol");
    let Some(body) = bonded_body(line, text) else {
        apply_line(env, ctx, data, text, locals, scale);
        return;
    };
    if idols_are_bonded && is_idol && !line.from_idol_unlock_source {
        apply_line(env, ctx, data, body, locals, scale);
    } else {
        bonded_lines.push((text.to_owned(), body.to_owned(), scale));
    }
}

pub(super) fn apply_mod_body(
    env: &mut Env,
    (ctx, data): (&ItemContext, &GameDataBundle),
    raw_line: &str,
    body: &str,
    locals: &mut Locals,
    scale: f64,
) {
    let result =
        parse_per_socket(body, &ctx.source, ctx.sockets, &env.parser).unwrap_or_else(|| {
            env.parser
                .parse_item_line_with_source(body, &ctx.source, data)
        });
    if !result.is_complete() {
        env.add_parsed(&result, raw_line);
        return;
    }
    let lower = body.to_lowercase();
    for m in result.mods {
        let Some(m) = slot_tags::resolve(m, &ctx.slot) else {
            continue;
        };
        // Upstream keeps the original modifier and adds a second one scaled by the effect
        // (`Item.lua:2831`). `PercentStat` rounds each of them up separately.
        let mut extra = m.clone();
        if let ModValue::Number(value) = &mut extra.value
            && scale.abs() > f64::EPSILON
        {
            *value = ((*value * scale * 100.0 + 0.5).floor() / 100.0).trunc();
            route_weapon_or_global(env, ctx, extra, locals, &lower);
        }
        route_weapon_or_global(env, ctx, m, locals, &lower);
    }
}

/// Reads one non-bonded line of an item. Local mods go to `locals`, others to the database.
fn apply_line(
    env: &mut Env,
    ctx: &ItemContext,
    data: &GameDataBundle,
    text: &str,
    locals: &mut Locals,
    scale: f64,
) {
    if let Some(name) = allocated_name(text) {
        env.allocates.push(name.to_owned());
        return;
    }
    apply_mod_body(env, (ctx, data), text, text, locals, scale);
}

fn route_weapon_or_global(
    env: &mut Env,
    ctx: &ItemContext,
    mut m: Mod,
    locals: &mut Locals,
    lower: &str,
) {
    if is_local_item_mod(ctx, &m, locals, lower) {
        return;
    }
    if ctx.is_weapon()
        && m.name == "Accuracy"
        && m.mod_type == ModType::Base
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && let Some(val) = m.value.as_number()
    {
        locals.weapon_accuracy += val;
    }
    if ctx.is_weapon()
        && let Some(cond) = ctx.hand_condition
        && needs_hand_condition(&m)
    {
        m.tags.push(ModTag::condition(cond));
    }
    if let Some(name) = ctx.bonus {
        env.gear.bonus_mods.entry(name).or_default().push(m.clone());
    }
    if ctx.for_minions {
        env.talisman_mods.push(m);
    } else {
        env.db.add_mod(m);
    }
}

#[cfg(test)]
mod tests {
    use super::parse_per_socket;
    use pob_core::mod_db::ModValue;

    #[test]
    fn per_socket_lines_scale_by_the_socket_count() -> Result<(), String> {
        let parser = crate::mod_parser::shipped_parser()?;
        let result = parse_per_socket("+10 to Spirit per Socket filled", "Item:Test", 5, &parser);
        let values: Vec<_> = result
            .iter()
            .flat_map(|r| r.mods.iter().map(|m| m.value.clone()))
            .collect();
        assert_eq!(values, vec![ModValue::Number(50.0)]);
        Ok(())
    }

    #[test]
    fn per_socket_enemy_crit_bonus_line_adds_nothing() -> Result<(), String> {
        let parser = crate::mod_parser::shipped_parser()?;
        let line = "Hits against you have 20% reduced Critical Damage Bonus per Socket filled";
        let result = parse_per_socket(line, "Item:Test", 5, &parser);
        assert!(result.is_some_and(|r| r.mods.is_empty()));
        Ok(())
    }
}
