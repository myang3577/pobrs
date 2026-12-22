//! Curses and marks applied to the enemy (`CalcPerform.lua` curse loop and slot assignment).

pub(super) mod extra;
mod party;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

use super::same_mod_params;
use crate::calc::modlib::{scale_mod_with, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::{Env, set_enemy_condition};

/// `data.cursePriority` keyed by granted effect ID for curses that replace each other when the
/// limit is exceeded.
const CURSE_PRIORITY: [(&str, u32); 36] = [
    ("TemporalChains", 1),
    ("AbyssalFiendTemporalChainsAura", 1),
    ("AxisTemporalChains", 1),
    ("AzmeriFabricationTemporalChains", 1),
    ("MonsterChanceToTemporalChainsOnHit1", 1),
    ("TalismanT1TemporalChains", 1),
    ("Enfeeble", 2),
    ("AbyssalFiendEnfeebleAura", 2),
    ("AxisEnfeeble", 2),
    ("AzmeriFabricationEnfeeble", 2),
    ("DelveMonsterEnfeebleOnHit", 2),
    ("NecromancerEnfeeble", 2),
    ("TalismanT2EnfeebleAura", 2),
    ("Vulnerability", 3),
    ("MonsterVulnerabilityOnHit1", 3),
    ("NecromancerVulnerability", 3),
    ("SeawitchVulnerability", 3),
    ("SkeletonVulnerability", 3),
    ("TalismanT1Vulnerability", 3),
    ("ElementalWeakness", 4),
    ("NecromancerElementalWeakness", 4),
    ("Flammability", 5),
    ("NecromancerFlammability", 5),
    ("Frostbite", 6),
    ("NecromancerFrostbite", 6),
    ("Conductivity", 7),
    ("NecromancerConductivity", 7),
    ("Despair", 8),
    ("AzmeriFabricationDespair", 8),
    ("Punishment", 9),
    ("AbyssalFiendPunishmentAura", 9),
    ("WarlordsMark", 10),
    ("MonsterWarlordsMark", 10),
    ("AssassinsMark", 11),
    ("SnipersMark", 12),
    ("PoachersMark", 13),
];
/// `data.cursePriority` of the item slots.
const SLOT_PRIORITY: [(&str, u32); 10] = [
    ("Weapon 1", 1000),
    ("Amulet", 2000),
    ("Helmet", 3000),
    ("Weapon 2", 4000),
    ("Body Armour", 5000),
    ("Gloves", 6000),
    ("Boots", 7000),
    ("Ring 1", 8000),
    ("Ring 2", 9000),
    ("Ring 3", 10000),
];
const SOCKET_PRIORITY_BASE: u32 = 100;
/// Highest socket position that counts, so socket priority stays below the slot priority.
const MAX_SOCKET_PRIORITY: u32 = 8;
const FROM_EQUIPMENT_PRIORITY: u32 = 11_000;
const FROM_AURA_PRIORITY: u32 = 20_000;

/// A curse or mark that wants a slot on the enemy.
#[derive(Debug, Clone)]
struct Curse {
    name: String,
    is_mark: bool,
    priority: u32,
    ignore_hex_limit: bool,
    socketed_limit: bool,
    mods: Vec<Mod>,
}

/// Curse modifiers of skills, collected while the buffs of the skills are computed.
#[derive(Debug, Default)]
pub(super) struct CursePass {
    /// Modifiers of the skill being processed, by curse name.
    building: BTreeMap<String, Vec<Mod>>,
    curses: Vec<Curse>,
    /// Curses of the minions of the player.
    minion_curses: Vec<Curse>,
    /// Additional curses of the minions.
    minion_limit: f64,
    /// Whether the player casts the curse of the last skill with the name.
    self_cast: BTreeMap<String, bool>,
    /// Curses of the party members.
    party_curses: Vec<Curse>,
    /// Curse limit of the party members.
    party_limit: f64,
}

/// The skill whose curse modifiers a [`CursePass`] finishes.
pub(super) struct CurseSource<'a> {
    pub(super) skill_id: &'a str,
    pub(super) types: &'a BTreeSet<String>,
    pub(super) skill_db: &'a dyn ModStore,
    pub(super) cfg: &'a EvalConfig,
    pub(super) slot: Option<&'a str>,
    /// Gem names of the socket group in socket order.
    pub(super) gem_names: &'a [String],
    pub(super) from_source: bool,
}

impl CursePass {
    /// Adds an unscaled modifier of the curse `name`. Equal `Base` and `Inc` modifiers add up.
    pub(super) fn add(&mut self, name: &str, m: Mod) {
        let list = self.building.entry(name.to_owned()).or_default();
        if matches!(m.mod_type, ModType::Base | ModType::Inc)
            && let Some(existing) = list.iter_mut().find(|d| same_mod_params(d, &m))
            && let (Some(a), Some(b)) = (existing.value.as_number(), m.value.as_number())
        {
            existing.value = ModValue::Number(a + b);
            return;
        }
        list.push(m);
    }

    /// Queues a curse modifier of a minion skill with the skill types `types`.
    pub(super) fn add_minion_curse(
        &mut self,
        env: &Env<'_>,
        (skill_id, name, m): (&str, &str, &Mod),
        (skill_db, cfg): (&dyn ModStore, &EvalConfig),
        types: &BTreeSet<String>,
    ) {
        let global = EvalConfig::default();
        if env.enemy_db.flag(&["Hexproof"], &global) && !types.contains("Mark") {
            return;
        }
        let on_self = ["CurseEffectOnSelf"];
        let inc = skill_db.sum(ModType::Inc, &["CurseEffect"], cfg)
            + env.enemy_db.sum(ModType::Inc, &on_self, &global);
        let more = skill_db.more(&["CurseEffect"], cfg) * env.enemy_db.more(&on_self, &global);
        let mut m = m.clone();
        scale_mod_with(&mut m, (1.0 + inc / 100.0) * more, &env.db.state);
        let curse = self.minion_curses.iter_mut().find(|c| c.name == name);
        if let Some(curse) = curse {
            curse.mods.push(m);
            return;
        }
        self.minion_curses.push(Curse {
            name: name.to_owned(),
            is_mark: false,
            priority: table_value(&CURSE_PRIORITY, skill_id) + SOCKET_PRIORITY_BASE,
            ignore_hex_limit: false,
            socketed_limit: false,
            mods: vec![m],
        });
    }

    /// Lets the minions apply `count` more curses.
    pub(super) fn add_minion_limit(&mut self, count: f64) {
        self.minion_limit = count;
    }

    /// Scales the collected modifiers of one skill by its curse effect and queues them.
    pub(super) fn finish_skill(&mut self, env: &Env<'_>, src: &CurseSource<'_>) {
        let building = std::mem::take(&mut self.building);
        let self_cast = !src.types.contains("Triggered") && !src.types.contains("Aura");
        for name in building.keys() {
            self.self_cast.insert(name.replace(' ', ""), self_cast);
        }
        let is_mark = src.types.contains("Mark");
        let ignore_hex_limit = !is_mark
            && (env.db.flag(&["CursesIgnoreHexLimit"], src.cfg)
                || skill_data_flag(src.skill_db, src.cfg, "ignoreHexLimit"));
        let hexproof = env.enemy_db.flag(&["Hexproof"], &EvalConfig::default());
        let ignores_hexproof = env
            .db
            .flag(&["CursesIgnoreHexproof"], &EvalConfig::default())
            || skill_data_flag(src.skill_db, src.cfg, "ignoreHexLimit")
            || skill_data_flag(src.skill_db, src.cfg, "ignoreHexproof");
        if hexproof && !ignores_hexproof && !is_mark {
            return;
        }
        let scale = curse_scale(env, src, is_mark);
        for (name, mut mods) in building {
            if !is_mark && is_self_only(env, &name) {
                continue;
            }
            for m in &mut mods {
                scale_mod_with(m, scale, &env.db.state);
            }
            let priority = priority(&name, src);
            self.curses.push(Curse {
                name,
                is_mark,
                priority,
                ignore_hex_limit,
                socketed_limit: env.db.flag(&["SocketedCursesAdditionalLimit"], src.cfg),
                mods,
            });
        }
    }
}

/// Whether the player casts the curse `name` on themself for Balance of Terror, and not on enemies.
fn is_self_only(env: &Env<'_>, name: &str) -> bool {
    let option = format!("balanceOfTerrorSelfCast{}", name.replace(' ', ""));
    env.config.flag(&option)
}

/// Effect multiplier of a curse (`CurseEffect` and `CurseEffectOnSelf` of the enemy).
fn curse_scale(env: &Env<'_>, src: &CurseSource<'_>, is_mark: bool) -> f64 {
    let enemy_cfg = EvalConfig::default();
    let is_aura = src.types.contains("Aura");
    if is_aura && env.db.flag(&["SelfAurasOnlyAffectYou"], &enemy_cfg) {
        return 0.0;
    }
    let mut inc = src.skill_db.sum(ModType::Inc, &["CurseEffect"], src.cfg)
        + env
            .enemy_db
            .sum(ModType::Inc, &["CurseEffectOnSelf"], &enemy_cfg);
    if is_aura && !src.types.contains("RemoteMined") {
        inc += src.skill_db.sum(ModType::Inc, &["AuraEffect"], src.cfg);
    }
    let mut more = src.skill_db.more(&["CurseEffect"], src.cfg);
    if !is_mark {
        more *= env.enemy_db.more(&["CurseEffectOnSelf"], &enemy_cfg);
    }
    (1.0 + inc / 100.0) * more
}

fn table_value(table: &[(&str, u32)], key: &str) -> u32 {
    table
        .iter()
        .find(|(name, _)| *name == key)
        .map_or(0, |(_, value)| *value)
}

/// Priority of a curse when more curses than the limit apply (`determineCursePriority`).
fn priority(name: &str, src: &CurseSource<'_>) -> u32 {
    let slot = src.slot.unwrap_or_default().replace(" Swap", "");
    let mut slot_priority = table_value(&SLOT_PRIORITY, &slot);
    if src.from_source && matches!(slot.as_str(), "Ring 2" | "Ring 3") {
        slot_priority = table_value(&SLOT_PRIORITY, "Ring 1");
    }
    let source_priority = if src.types.contains("Aura") {
        FROM_AURA_PRIORITY
    } else if src.from_source {
        FROM_EQUIPMENT_PRIORITY
    } else {
        0
    };
    // The socket of the gem with the name of the curse, else the first socket.
    let socket = src
        .gem_names
        .iter()
        .position(|gem| gem == name)
        .map_or(1, |index| u32::try_from(index + 1).unwrap_or(u32::MAX));
    table_value(&CURSE_PRIORITY, src.skill_id)
        + socket.min(MAX_SOCKET_PRIORITY) * SOCKET_PRIORITY_BASE
        + slot_priority
        + source_priority
}

/// Number of curses the enemy can have (`EnemyCurseLimit`).
pub(in crate::calc) fn curse_limit(db: &dyn ModStore, out: &Poe1CalcOutput) -> f64 {
    let cfg = EvalConfig::default();
    if db.flag(&["CurseLimitIsMaximumPowerCharges"], &cfg) {
        out.stat("PowerChargesMax")
    } else {
        1.0 + db.sum(ModType::Base, &["EnemyCurseLimit"], &cfg)
    }
}

/// Finds the slot of `curse` among the first `limit` slots (`CalcPerform.lua:3341-3358`).
///
/// A free slot wins. Otherwise the last slot of lower priority wins, and a curse of the same name
/// only replaces its own slot when it has a higher priority.
fn find_slot(slots: &[Curse], curse: &Curse, limit: usize, mark_slotted: bool) -> Option<usize> {
    if curse.is_mark && mark_slotted {
        return None;
    }
    let mut slot = None;
    for i in 0..limit {
        let Some(existing) = slots.get(i) else {
            return Some(i);
        };
        if existing.name == curse.name {
            return (existing.priority < curse.priority).then_some(i);
        }
        if existing.priority < curse.priority {
            slot = Some(i);
        }
    }
    slot
}

/// Assigns curses to the limited slots. Higher priority curses replace lower ones.
fn assign_slots(
    curses: Vec<Curse>,
    limit: usize,
    others: [(&[Curse], usize); 2],
    extra_limit: usize,
) -> Vec<Curse> {
    let mut slots: Vec<Curse> = Vec::new();
    let mut mark_slotted = false;
    let of_player = curses.iter().map(|curse| (curse, limit));
    let of_others = others
        .into_iter()
        .flat_map(|(source, limit)| source.iter().map(move |curse| (curse, limit)));
    for (curse, limit) in of_player
        .chain(of_others)
        .filter(|(c, _)| !c.ignore_hex_limit && !c.socketed_limit)
    {
        let Some(i) = find_slot(&slots, curse, limit, mark_slotted) else {
            continue;
        };
        if slots.get(i).is_some_and(|c| c.is_mark) {
            mark_slotted = false;
        }
        if i < slots.len() {
            slots[i] = curse.clone();
        } else {
            slots.push(curse.clone());
        }
        mark_slotted |= curse.is_mark;
    }
    for curse in curses
        .into_iter()
        .filter(|c| c.ignore_hex_limit || c.socketed_limit)
    {
        add_beyond_limit(&mut slots, curse, extra_limit);
    }
    slots
}

/// Adds a curse that ignores the hex limit or uses the socketed curse limit.
fn add_beyond_limit(slots: &mut Vec<Curse>, curse: Curse, socketed_limit: usize) {
    let mut skip = false;
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.name == curse.name {
            if slot.priority < curse.priority {
                *slot = curse.clone();
            }
            skip = true;
            break;
        }
        if !curse.ignore_hex_limit && i + 1 >= socketed_limit {
            skip = true;
        }
    }
    if !skip {
        slots.push(curse);
    }
}

/// Puts the slotted curses on the enemy.
pub(super) fn apply(env: &mut Env<'_>, pass: CursePass, out: &Poe1CalcOutput) {
    for (name, self_cast) in &pass.self_cast {
        let condition = format!("SelfCast{name}");
        env.db.state.set_condition(&condition, *self_cast);
    }
    if pass.curses.is_empty() && pass.minion_curses.is_empty() && pass.party_curses.is_empty() {
        return;
    }
    let limit = curse_limit(&env.db, out).max(0.0).floor();
    let socketed = 1.0
        + env.db.sum(
            ModType::Base,
            &["SocketedCursesHexLimitValue"],
            &EvalConfig::default(),
        );
    let slots = assign_slots(
        pass.curses,
        float_to_count(limit),
        [
            (&pass.minion_curses, float_to_count(1.0 + pass.minion_limit)),
            (&pass.party_curses, float_to_count(pass.party_limit)),
        ],
        float_to_count(socketed),
    );
    env.db.state.set_multiplier(
        "CurseOnEnemy",
        f64::from(u32::try_from(slots.len()).unwrap_or(u32::MAX)),
    );
    env.effects.curses = slots
        .iter()
        .map(|curse| (curse.name.clone(), curse.mods.clone()))
        .collect();
    for curse in slots {
        set_enemy_condition((&mut env.db, &mut env.enemy_db), "Cursed");
        if curse.is_mark {
            set_enemy_condition((&mut env.db, &mut env.enemy_db), "Marked");
        }
        for m in curse.mods {
            env.enemy_db.add_mod(m);
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "limits are small and clamped to be non-negative"
)]
fn float_to_count(value: f64) -> usize {
    value.clamp(0.0, 1000.0) as usize
}
