//! The parse pipeline: normalize, then scan form, tags, name, flags, and suffix.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue, SocketedInTag};

use super::ParseResult;
use super::flags::{MOD_FLAGS, PRE_FLAGS, pre_flag_subject};
use super::form::{DamageScope, FormKind, FormMatch, scan_form};
use super::name_tables::{
    AILMENTS_NAMES, EFFECTS_NAMES, FLASK_NAMES, MINION_LIMIT_NAMES, PLACED_SKILL_NAMES,
    RECOVERY_NAMES, TAKEN_NAMES,
};
use super::names::{DAMAGE_NAMES, DEFENCE_NAMES, RESOURCE_NAMES, UTILITY_NAMES};
use super::normalize::normalize;
use super::real_mods::REAL_NAMES;
use super::scan::PhraseIndex;
use super::spec::{AuraWrap, FlagEntry, NameEntry, TagSpec, TextEntry};
use super::special;
use super::tables::{PENETRATION, SUFFIXES, damage_type, resources};
use super::tags::scan_tag;

/// Everything collected from a line before the mods are built.
#[derive(Default)]
struct Parts {
    names: Vec<String>,
    values: Vec<f64>,
    mod_type: Option<ModType>,
    flags: u64,
    keywords: u64,
    pre_tags: Vec<ModTag>,
    name_tags: Vec<ModTag>,
    flag_tags: Vec<ModTag>,
    scan_tags: Vec<ModTag>,
    suffixes: &'static [&'static str],
    aura: AuraWrap,
}

fn tags_of(specs: &[TagSpec]) -> Vec<ModTag> {
    specs.iter().map(|t| t.to_tag()).collect()
}

/// Every name table, in tie-breaking order.
static NAMES: LazyLock<PhraseIndex<NameEntry>> = LazyLock::new(|| {
    PhraseIndex::new(&[
        RESOURCE_NAMES,
        RECOVERY_NAMES,
        MINION_LIMIT_NAMES,
        PLACED_SKILL_NAMES,
        FLASK_NAMES,
        TAKEN_NAMES,
        AILMENTS_NAMES,
        EFFECTS_NAMES,
        DEFENCE_NAMES,
        UTILITY_NAMES,
        DAMAGE_NAMES,
        REAL_NAMES,
    ])
});
static PRE_FLAG_INDEX: LazyLock<PhraseIndex<FlagEntry>> =
    LazyLock::new(|| PhraseIndex::new(&[PRE_FLAGS]));
static MOD_FLAG_INDEX: LazyLock<PhraseIndex<FlagEntry>> =
    LazyLock::new(|| PhraseIndex::new(&[MOD_FLAGS]));
static SUFFIX_INDEX: LazyLock<PhraseIndex<TextEntry>> =
    LazyLock::new(|| PhraseIndex::new(&[SUFFIXES]));
static PENETRATION_INDEX: LazyLock<PhraseIndex<TextEntry>> =
    LazyLock::new(|| PhraseIndex::new(&[PENETRATION]));

fn finish(mods: Vec<Mod>, line: &str) -> ParseResult {
    let rest = line.trim();
    ParseResult {
        mods,
        unparsed_remainder: (!rest.is_empty()).then(|| rest.to_owned()),
    }
}

fn parse_normalized(line: &str) -> ParseResult {
    if let Some(mods) = special::lookup(line) {
        return ParseResult {
            mods,
            unparsed_remainder: None,
        };
    }
    if let Some(result) = super::parse_keystone(line) {
        return result;
    }
    parse_generic(line.to_owned())
}

fn rewrite_within_metres(line: &str) -> Option<String> {
    let idx = line.find("within ")?;
    let after = &line[idx + "within ".len()..];
    let num_len = after
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    if num_len == 0 {
        return None;
    }
    let unit = after[num_len..]
        .strip_prefix(" metres")
        .or_else(|| after[num_len..].strip_prefix(" metre"))?;
    let prefix = line[..idx].trim_end();
    for noun in ["allies", "enemies", "enemy"] {
        if let Some(head) = prefix.strip_suffix(noun) {
            return Some(format!("{head}nearby {noun}{unit}"));
        }
    }
    None
}

/// Parses one line without a cache.
pub(super) fn parse_uncached(line: &str) -> ParseResult {
    let line = normalize(line);
    let result = parse_normalized(&line);
    if result.unparsed_remainder.is_none() && !result.mods.is_empty() {
        return result;
    }
    if let Some(rewritten) = rewrite_within_metres(&line) {
        let retry = parse_normalized(&rewritten);
        if retry.unparsed_remainder.is_none() && !retry.mods.is_empty() {
            return retry;
        }
    }
    if let Some(tag) = scan_tag(&line)
        && tag.aura == AuraWrap::None
        && let Some(mut mods) = special::lookup(tag.rest.trim())
        && !mods.is_empty()
    {
        for m in &mut mods {
            m.tags.extend(tag.tags.clone());
        }
        return ParseResult {
            mods,
            unparsed_remainder: None,
        };
    }
    result
}

fn consume_pre_flags(parts: &mut Parts, line: &mut String) {
    if let Some((flags, keywords, used)) = pre_flag_subject(line) {
        parts.flags |= flags;
        parts.keywords |= keywords;
        *line = line[used..].to_owned();
    } else if let Some(s) = PRE_FLAG_INDEX.scan_start(line) {
        apply_flag(parts, s.entry, true);
        *line = s.rest;
    }
}

fn consume_tags(parts: &mut Parts, line: &mut String) {
    for _ in 0..4 {
        let Some(tag) = scan_tag(line) else { break };
        parts.scan_tags.extend(tag.tags);
        if parts.aura == AuraWrap::None && tag.aura != AuraWrap::None {
            parts.aura = tag.aura;
        }
        *line = tag.rest;
    }
}

fn parse_generic(mut line: String) -> ParseResult {
    let mut parts = Parts {
        suffixes: &[""],
        ..Parts::default()
    };
    consume_pre_flags(&mut parts, &mut line);
    let Some(form) = scan_form(&line) else {
        return finish(Vec::new(), &line);
    };
    line.clone_from(&form.rest);
    consume_tags(&mut parts, &mut line);
    if resolve(&form, &mut parts, &mut line).is_none() {
        return finish(Vec::new(), &line);
    }
    let mut flagged = false;
    for _ in 0..2 {
        let Some(s) = MOD_FLAG_INDEX.scan(&line) else {
            break;
        };
        if s.entry.flags != 0 || s.entry.keywords != 0 || !s.entry.tags.is_empty() {
            flagged = true;
        }
        apply_flag(&mut parts, s.entry, false);
        line = s.rest;
    }
    if let FormKind::Damage(scope) = form.kind
        && !flagged
    {
        parts.keywords |= damage_keywords(scope);
    }
    if matches!(form.kind, FormKind::Base | FormKind::Gain | FormKind::Lose)
        && let Some(s) = SUFFIX_INDEX.scan(&line)
    {
        parts.suffixes = s.entry.1;
        line = s.rest;
    }
    finish(build(&parts), &line)
}

fn damage_keywords(scope: DamageScope) -> u64 {
    match scope {
        DamageScope::Plain => 0,
        DamageScope::Attacks => KeywordFlags::ATTACK.bits(),
        DamageScope::Spells => KeywordFlags::SPELL.bits(),
        DamageScope::Both => (KeywordFlags::ATTACK | KeywordFlags::SPELL).bits(),
    }
}

fn apply_flag(parts: &mut Parts, entry: &FlagEntry, pre: bool) {
    parts.flags |= entry.flags;
    parts.keywords |= entry.keywords;
    if entry.aura != AuraWrap::None && parts.aura == AuraWrap::None {
        parts.aura = entry.aura;
    }
    let tags = tags_of(entry.tags);
    if pre {
        parts.pre_tags.extend(tags);
    } else {
        parts.flag_tags.extend(tags);
    }
}

/// Finds the stat names and values for the form. Returns `None` when the line is unsupported.
fn resolve(form: &FormMatch, parts: &mut Parts, line: &mut String) -> Option<()> {
    let first = form.caps.nums.first().copied().unwrap_or_default();
    match form.kind {
        FormKind::Inc | FormKind::Red => simple(parts, line, ModType::Inc, first, form.kind),
        FormKind::More | FormKind::Less => simple(parts, line, ModType::More, first, form.kind),
        FormKind::Base | FormKind::Chance | FormKind::Gain | FormKind::Lose => {
            simple(parts, line, ModType::Base, first, form.kind)
        }
        FormKind::Pen => {
            let s = PENETRATION_INDEX.scan(line)?;
            parts.names = vec![s.entry.1[0].to_owned()];
            parts.mod_type = Some(ModType::Base);
            parts.values = vec![first];
            *line = s.rest;
            if let Some(extra) = NAMES.scan(line) {
                *line = extra.rest;
            }
            Some(())
        }
        FormKind::RegenFlat | FormKind::RegenPercent => {
            let found = resources(form.caps.texts.first()?)?;
            let percent = form.kind == FormKind::RegenPercent;
            parts.names = found.iter().map(|r| format!("{r}Regen")).collect();
            parts.suffixes = if percent { &["Percent"] } else { &[""] };
            parts.mod_type = Some(ModType::Base);
            parts.values = vec![first; found.len()];
            Some(())
        }
        FormKind::Damage(_) => {
            let prefix = damage_type(form.caps.texts.first()?)?;
            parts.names = vec![format!("{prefix}Min"), format!("{prefix}Max")];
            parts.mod_type = Some(ModType::Base);
            parts.values.clone_from(&form.caps.nums);
            Some(())
        }
    }
}

/// Handles the forms that only carry a value and a name.
fn simple(
    parts: &mut Parts,
    line: &mut String,
    mod_type: ModType,
    value: f64,
    kind: FormKind,
) -> Option<()> {
    let negative = matches!(kind, FormKind::Red | FormKind::Less | FormKind::Lose);
    parts.mod_type = Some(mod_type);
    parts.values = vec![if negative { -value } else { value }];
    apply_name(parts, line)
}

fn apply_name(parts: &mut Parts, line: &mut String) -> Option<()> {
    let s = NAMES.scan(line)?;
    parts.names = s.entry.names.iter().map(|n| (*n).to_owned()).collect();
    parts.flags |= s.entry.flags;
    parts.keywords |= s.entry.keywords;
    parts.name_tags = tags_of(s.entry.tags);
    *line = s.rest;
    Some(())
}

pub(crate) fn wrap_aura_mod(
    inner: Mod,
    name: &str,
    only_allies: bool,
    outer_tags: Vec<ModTag>,
) -> Mod {
    let mut entry = BTreeMap::from([
        (
            "mod".to_owned(),
            ModValue::Text(serde_json::to_string(&inner).unwrap_or_default()),
        ),
        ("value".to_owned(), inner.value),
    ]);
    if only_allies {
        entry.insert("only_allies".to_owned(), ModValue::Bool(true));
    }
    let mut m = Mod::new(name, ModType::List, ModValue::ListEntry(entry));
    m.tags = outer_tags;
    m
}

/// Sets `actor = "enemy"` on a tag that carries an actor field (`ModParser.lua:7113-7116`).
fn set_tag_actor_enemy(tag: &mut ModTag) {
    let enemy = || Some("enemy".to_owned());
    match tag {
        ModTag::ActorCondition { actor, .. } => *actor = enemy(),
        ModTag::Multiplier(t) => t.actor = enemy(),
        ModTag::PerStat(t) => t.actor = enemy(),
        ModTag::PercentStat(t) => t.actor = enemy(),
        ModTag::MultiplierThreshold(t) => t.actor = enemy(),
        _ => {}
    }
}

fn build(parts: &Parts) -> Vec<Mod> {
    let mod_type = parts.mod_type.unwrap_or(ModType::Base);
    let mut mods = Vec::new();
    for (i, name) in parts.names.iter().enumerate() {
        let value = parts
            .values
            .get(i)
            .or(parts.values.first())
            .copied()
            .unwrap_or_default();
        for suffix in parts.suffixes {
            let mut m = Mod::number(&format!("{name}{suffix}"), mod_type, value)
                .with_flags(ModFlags::from_bits(parts.flags))
                .with_keyword_flags(KeywordFlags::from_bits(parts.keywords));
            let outer_tags: Vec<ModTag> = [&parts.pre_tags, &parts.flag_tags, &parts.scan_tags]
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            match parts.aura {
                AuraWrap::None => {
                    m.tags = [parts.name_tags.clone(), outer_tags].concat();
                    mods.push(m);
                }
                AuraWrap::PlayerAndAllies => {
                    m.tags.clone_from(&parts.name_tags);
                    mods.push(wrap_aura_mod(m, "ExtraAura", false, outer_tags));
                }
                AuraWrap::OnlyAllies => {
                    m.tags.clone_from(&parts.name_tags);
                    mods.push(wrap_aura_mod(m, "ExtraAura", true, outer_tags));
                }
                AuraWrap::EnemyModifier => {
                    m.tags = [parts.name_tags.clone(), outer_tags].concat();
                    mods.push(wrap_aura_mod(m, "EnemyModifier", false, Vec::new()));
                }
                AuraWrap::EnemyModifierActorEnemy => {
                    m.tags = [parts.name_tags.clone(), outer_tags].concat();
                    if let Some(first) = m.tags.first_mut() {
                        set_tag_actor_enemy(first);
                    }
                    mods.push(wrap_aura_mod(m, "EnemyModifier", false, Vec::new()));
                }
                AuraWrap::MinionModifier => {
                    m.tags = [
                        parts.name_tags.clone(),
                        parts.flag_tags.clone(),
                        parts.scan_tags.clone(),
                    ]
                    .concat();
                    mods.push(wrap_aura_mod(
                        m,
                        "MinionModifier",
                        false,
                        parts.pre_tags.clone(),
                    ));
                }
                AuraWrap::SocketedSkill => {
                    m.tags = [parts.name_tags.clone(), outer_tags].concat();
                    let socketed = vec![ModTag::SocketedIn(SocketedInTag::default())];
                    mods.push(wrap_aura_mod(m, "ExtraSkillMod", false, socketed));
                }
                AuraWrap::SocketedKeyword(keyword) => {
                    m.tags = [parts.name_tags.clone(), outer_tags].concat();
                    let socketed = vec![ModTag::SocketedIn(SocketedInTag {
                        keyword: Some(keyword.to_owned()),
                        ..SocketedInTag::default()
                    })];
                    mods.push(wrap_aura_mod(m, "ExtraSkillMod", false, socketed));
                }
                AuraWrap::ExtraAuraEffect => {
                    m.tags = [parts.name_tags.clone(), outer_tags].concat();
                    mods.push(wrap_aura_mod(m, "ExtraAuraEffect", false, Vec::new()));
                }
            }
        }
    }
    mods
}
