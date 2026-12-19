//! Block chances and block effect (`CalcDefence.lua`).

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;

use pob_core::mod_db::{ModStore, ModType, ModValue};

use super::{calcs, cfg, modifier, round};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

fn effective_block_chance(env: &Env, base_chance: f64, block_type: &str) -> f64 {
    let c = cfg();
    let effective = env.mode.effective();
    let mut eff = base_chance;
    if effective {
        let reduced = env.enemy_db.sum(ModType::Base, &["reduceEnemyBlock"], &c);
        eff = (base_chance - reduced).max(0.0);
    }
    let is_lucky = effective && env.db.flag(&[&format!("{block_type}IsLucky")], &c);
    let is_unlucky = effective && env.db.flag(&[&format!("{block_type}IsUnlucky")], &c);
    let worst_of = crate::calc::ehp::unlucky_worst_of(env);
    let mut luck =
        (if is_lucky { 2.0 } else { 1.0 }) / (if is_unlucky { 2.0 } else { 1.0 }) / worst_of;
    while (luck - 1.0).abs() > 1e-9 {
        if luck > 1.0 {
            luck /= 2.0;
            eff = (1.0 - (1.0 - eff / 100.0).powi(2)) * 100.0;
        } else {
            luck *= 2.0;
            eff = eff / 100.0 * eff;
        }
    }
    eff
}

/// Block chances before enemy modifiers.
struct BlockChances {
    attack: f64,
    projectile: f64,
    spell: f64,
    spell_projectile: f64,
}

/// Maximum block chance: an override or the sum of the base and bonus stats, limited by the cap.
fn max_chance(env: &Env, names: &[&str], cap: f64) -> f64 {
    let c = cfg();
    match env.db.override_val(&["BlockChanceMax"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, names, &c),
    }
    .min(cap)
}

/// Attack block and projectile block chance with the part over the cap.
fn attack_block(env: &Env, shield: f64, max: f64, inc: f64, more: f64) -> (f64, f64, f64) {
    let c = cfg();
    let allied_block = env
        .party_member
        .stat("BlockChance")
        .filter(|_| env.has_flag("BlockAttackChanceIsEqualToPartyMember"));
    let (block, over_cap) = if let Some(chance) = allied_block {
        (chance.min(max), 0.0)
    } else if env.db.flag(&["MaxBlockIfNotBlockedRecently"], &c) {
        (max, 0.0)
    } else {
        let base = shield + env.db.sum(ModType::Base, &["BlockChance"], &c);
        let total = round(base * (1.0 + inc / 100.0) * more);
        (total.min(max), (total - max).max(0.0))
    };
    let proj_block = (block
        + env.db.sum(ModType::Base, &["ProjectileBlockChance"], &c)
            * modifier(env, &["BlockChance"]))
    .min(max);
    (block, proj_block, over_cap)
}

/// Spell block, spell projectile block, and the spell part over the cap.
fn spell_block(
    env: &Env,
    spell_max: f64,
    inc: f64,
    more: f64,
    attack: (f64, f64, f64),
) -> (f64, f64, f64) {
    let c = cfg();
    let (block, proj_block, over_cap) = attack;
    if env.db.flag(&["MaxSpellBlockIfNotBlockedRecently"], &c) {
        return (spell_max, spell_max, 0.0);
    }
    if env.db.flag(&["SpellBlockChanceIsBlockChance"], &c) {
        return (block, proj_block, over_cap);
    }
    let spell_base = env.db.sum(ModType::Base, &["SpellBlockChance"], &c);
    let spell_total = round(block + spell_base * (1.0 + inc / 100.0) * more);
    let sb = spell_total.min(spell_max);
    let so = (spell_total - spell_max).max(0.0);
    let spb = (sb
        + env
            .db
            .sum(ModType::Base, &["ProjectileSpellBlockChance"], &c)
            * modifier(env, &["SpellBlockChance"]))
    .min(spell_max)
    .max(proj_block)
    .max(0.0);
    (sb, spb, so)
}

fn record_effective(env: &Env, chances: &BlockChances, out: &mut CalcOutput) {
    let eff_block = effective_block_chance(env, chances.attack, "BlockChance");
    let eff_proj = effective_block_chance(env, chances.projectile, "ProjectileBlockChance");
    let eff_spell = effective_block_chance(env, chances.spell, "SpellBlockChance");
    let eff_spell_proj =
        effective_block_chance(env, chances.spell_projectile, "SpellProjectileBlockChance");
    out.set("EffectiveBlockChance", eff_block);
    out.set("EffectiveProjectileBlockChance", eff_proj);
    out.set("EffectiveSpellBlockChance", eff_spell);
    out.set("EffectiveSpellProjectileBlockChance", eff_spell_proj);
    out.set(
        "EffectiveAverageBlockChance",
        (eff_block + eff_proj + eff_spell + eff_spell_proj) / 4.0,
    );
    let block_effect = 100.0 - env.db.sum(ModType::Base, &["BlockEffect"], &cfg());
    out.set("BlockEffect", block_effect);
    if block_effect != 0.0 {
        out.set_flag("ShowBlockEffect", true);
        out.set("DamageTakenOnBlock", 100.0 - block_effect);
    }
}

pub(super) fn block(
    env: &Env,
    doc: &BuildDocument,
    out: &mut CalcOutput,
    breakdown: Option<&mut StatBreakdown>,
) {
    let c = cfg();
    let cap = env.misc.block_chance_cap;
    // The cap also limits an override.
    let max = env
        .party_member
        .stat("BlockChanceMax")
        .filter(|_| env.has_flag("MaximumBlockAttackChanceIsEqualToPartyMember"))
        .unwrap_or_else(|| max_chance(env, &["BaseBlockChanceMax", "BlockChanceMax"], cap));
    let shield = match env.db.override_val(&["ReplaceShieldBlock"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.gear.block_chance,
    };
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &c);
    let more = env.db.more(&["BlockChance"], &c);
    let attack = attack_block(env, shield, max, inc, more);
    let spell_max = if env.db.flag(&["SpellBlockChanceMaxIsBlockChanceMax"], &c) {
        max
    } else {
        max_chance(
            env,
            &[
                "BaseSpellBlockChanceMax",
                "SpellBlockChanceMax",
                "BlockChanceMax",
            ],
            cap,
        )
    };
    let (spell, spell_projectile, spell_over_cap) = spell_block(env, spell_max, inc, more, attack);
    let (mut block, mut proj_block, over_cap) = attack;
    if let Some(b) = out.breakdown() {
        let values = calcs::pools::Block {
            base: shield,
            max,
            total: block + over_cap,
            spell_max,
            spell_total: spell + spell_over_cap,
        };
        calcs::pools::block(b, &values);
    }
    let (mut spell_block, mut spell_proj_block) = (spell, spell_projectile);

    let cannot_be_blocked = env.enemy_db.flag(&["CannotBeBlocked"], &c);
    if env.db.flag(&["CannotBlockAttacks"], &c) || cannot_be_blocked {
        block = 0.0;
        proj_block = 0.0;
    }
    let spell_disabled = env.db.flag(&["CannotBlockSpells"], &c) || cannot_be_blocked;
    if let Some(b) = breakdown {
        crate::calc::breakdown::defense::capture_spell_block(
            b,
            env,
            doc,
            (attack.0, max, spell_max, spell_disabled),
        );
    }
    if spell_disabled {
        spell_block = 0.0;
        spell_proj_block = 0.0;
    }

    out.set("ShieldBlockChance", env.gear.block_chance);
    out.set("BlockChanceMax", max);
    out.set("BlockChance", block);
    out.set("BlockChanceOverCap", over_cap);
    out.set("ProjectileBlockChance", proj_block);
    out.set("SpellBlockChanceMax", spell_max);
    out.set("SpellBlockChance", spell_block);
    out.set("SpellBlockChanceOverCap", spell_over_cap);
    out.set("SpellProjectileBlockChance", spell_proj_block);
    let chances = BlockChances {
        attack: block,
        projectile: proj_block,
        spell: spell_block,
        spell_projectile: spell_proj_block,
    };
    record_effective(env, &chances, out);
}
