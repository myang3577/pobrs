//! Flag tables, following `modFlagList` and `preFlagList` in `ModParser.lua`.

use pob_core::mod_db::{KeywordFlags, ModFlags};

use super::spec::{
    AuraWrap, FlagEntry as F, TagSpec, WEAPON_1H, WEAPON_2H, WEAPON_MELEE, WEAPON_RANGED,
    skill_type,
};

const HIT: u64 = ModFlags::HIT.bits();
const ATTACK: u64 = ModFlags::ATTACK.bits();
const SPELL: u64 = ModFlags::SPELL.bits();
const MELEE: u64 = ModFlags::MELEE.bits();
const AREA: u64 = ModFlags::AREA.bits();
const PROJECTILE: u64 = ModFlags::PROJECTILE.bits();
const DOT: u64 = ModFlags::DOT.bits();
const AILMENT: u64 = ModFlags::AILMENT.bits();
const AXE: u64 = ModFlags::AXE.bits();
const BOW: u64 = ModFlags::BOW.bits();
const CLAW: u64 = ModFlags::CLAW.bits();
const DAGGER: u64 = ModFlags::DAGGER.bits();
const MACE: u64 = ModFlags::MACE.bits();
const STAFF: u64 = ModFlags::STAFF.bits();
const SWORD: u64 = ModFlags::SWORD.bits();
const WAND: u64 = ModFlags::WAND.bits();
const UNARMED: u64 = ModFlags::UNARMED.bits();
const KW_CURSE: u64 = KeywordFlags::CURSE.bits();
const KW_ATTACK: u64 = KeywordFlags::ATTACK.bits();
const KW_SPELL: u64 = KeywordFlags::SPELL.bits();
const KW_HIT: u64 = KeywordFlags::HIT.bits();
const KW_AILMENT: u64 = KeywordFlags::AILMENT.bits();
const KW_FIRE: u64 = KeywordFlags::FIRE.bits();
const KW_COLD: u64 = KeywordFlags::COLD.bits();
const KW_LIGHTNING: u64 = KeywordFlags::LIGHTNING.bits();
const KW_PHYSICAL: u64 = KeywordFlags::PHYSICAL.bits();
const KW_CHAOS: u64 = KeywordFlags::CHAOS.bits();
const KW_MINE: u64 = KeywordFlags::MINE.bits();
const KW_BRAND: u64 = KeywordFlags::BRAND.bits();
const KW_TOTEM: u64 = KeywordFlags::TOTEM.bits();
const KW_TRAP: u64 = KeywordFlags::TRAP.bits();
const KW_WARCRY: u64 = KeywordFlags::WARCRY.bits();

const AURA_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::AURA)];
const GOLEM_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::GOLEM)];
const HERALD_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::HERALD)];
const MELEE_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::MELEE)];
const RANGED_ATTACK_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::RANGED_ATTACK)];
const TRIGGERED_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::TRIGGERED)];
const BRAND_SKILL: &[TagSpec] = &[TagSpec::Skill(skill_type::BRAND)];

/// Phrases that restrict a modifier to a damage mode or weapon (`modFlagList`).
pub(super) static MOD_FLAGS: &[F] = &[
    F::flag("against damage over time").flags(DOT),
    F::flag("with axes").flags(AXE | HIT),
    F::flag("to axe attacks").flags(AXE | HIT),
    F::flag("with axe attacks").flags(AXE | HIT),
    F::flag("with bows").flags(BOW | HIT),
    F::flag("to bow attacks").flags(BOW | HIT),
    F::flag("with bow attacks").flags(BOW | HIT),
    F::flag("with claws").flags(CLAW | HIT),
    F::flag("to claw attacks").flags(CLAW | HIT),
    F::flag("with claw attacks").flags(CLAW | HIT),
    F::flag("with daggers").flags(DAGGER | HIT),
    F::flag("to dagger attacks").flags(DAGGER | HIT),
    F::flag("with dagger attacks").flags(DAGGER | HIT),
    F::flag("with maces").flags(MACE | HIT),
    F::flag("with maces or sceptres").flags(MACE | HIT),
    F::flag("with maces and sceptres").flags(MACE | HIT),
    F::flag("to mace or sceptre attacks").flags(MACE | HIT),
    F::flag("to mace and sceptre attacks").flags(MACE | HIT),
    F::flag("with bow skills").keywords(KeywordFlags::BOW.bits()),
    F::flag("to mace attacks").flags(MACE | HIT),
    F::flag("with mace attacks").flags(MACE | HIT),
    F::flag("with staves").flags(STAFF | HIT),
    F::flag("to staff attacks").flags(STAFF | HIT),
    F::flag("with staff attacks").flags(STAFF | HIT),
    F::flag("with swords").flags(SWORD | HIT),
    F::flag("to sword attacks").flags(SWORD | HIT),
    F::flag("with sword attacks").flags(SWORD | HIT),
    F::flag("with wands").flags(WAND | HIT),
    F::flag("to wand attacks").flags(WAND | HIT),
    F::flag("with wand attacks").flags(WAND | HIT),
    F::flag("unarmed").flags(UNARMED | HIT),
    F::flag("with unarmed attacks").flags(UNARMED | HIT),
    F::flag("with melee weapons").flags(WEAPON_MELEE),
    F::flag("with one handed weapons").flags(WEAPON_1H | HIT),
    F::flag("with one handed melee weapons").flags(WEAPON_1H | WEAPON_MELEE | HIT),
    F::flag("with two handed weapons").flags(WEAPON_2H | HIT),
    F::flag("with two handed melee weapons").flags(WEAPON_2H | WEAPON_MELEE | HIT),
    F::flag("with ranged weapons").flags(WEAPON_RANGED | HIT),
    F::flag("with weapons").flags(ModFlags::WEAPON.bits()),
    F::flag("spell").flags(SPELL),
    F::flag("for spells").flags(SPELL),
    F::flag("for spell damage").flags(SPELL),
    F::flag("with spell damage").flags(SPELL),
    F::flag("with spells").keywords(KW_SPELL),
    F::flag("with spell skills").keywords(KW_SPELL),
    F::flag("with triggered spells")
        .keywords(KW_SPELL)
        .tags(TRIGGERED_SKILL),
    F::flag("for attacks").flags(ATTACK),
    F::flag("for attack damage").flags(ATTACK),
    F::flag("with attacks").keywords(KW_ATTACK),
    F::flag("with attack skills").keywords(KW_ATTACK),
    F::flag("of aura skills").tags(AURA_SKILL),
    F::flag("of curse aura skills")
        .keywords(KW_CURSE)
        .tags(AURA_SKILL),
    F::flag("of herald skills").tags(HERALD_SKILL),
    F::flag("with herald skills").tags(HERALD_SKILL),
    F::flag("with mines").keywords(KW_MINE),
    F::flag("with traps").keywords(KW_TRAP),
    F::flag("with totems").keywords(KW_TOTEM),
    F::flag("with brand skills").tags(BRAND_SKILL),
    F::flag("brand").keywords(KW_BRAND),
    F::flag("with elemental skills").keywords(KW_FIRE | KW_COLD | KW_LIGHTNING),
    F::flag("with cold skills").keywords(KW_COLD),
    F::flag("with fire skills").keywords(KW_FIRE),
    F::flag("with lightning skills").keywords(KW_LIGHTNING),
    F::flag("with physical skills").keywords(KW_PHYSICAL),
    F::flag("with chaos skills").keywords(KW_CHAOS),
    F::flag("melee").flags(MELEE),
    F::flag("with melee attacks").flags(MELEE),
    F::flag("with hits").keywords(KW_HIT),
    F::flag("with hits and ailments").keywords(KW_HIT | KW_AILMENT),
    F::flag("with physical damage").tags(&[TagSpec::Cond("PhysicalHasDamage")]),
    F::flag("with lightning damage").tags(&[TagSpec::Cond("LightningHasDamage")]),
    F::flag("with cold damage").tags(&[TagSpec::Cond("ColdHasDamage")]),
    F::flag("with fire damage").tags(&[TagSpec::Cond("FireHasDamage")]),
    F::flag("with chaos damage").tags(&[TagSpec::Cond("ChaosHasDamage")]),
    F::flag("with ailments").flags(AILMENT),
    F::flag("for ailments").flags(AILMENT),
    F::flag("for poison").keywords(KeywordFlags::POISON.bits() | KeywordFlags::MATCH_ALL.bits()),
    F::flag("warcry").keywords(KW_WARCRY),
    F::flag("against you").aura(AuraWrap::EnemyModifierActorEnemy),
    F::flag("area").flags(AREA),
    F::flag("projectile").flags(PROJECTILE),
];

/// Prefix phrases and the flags they add (`preFlagList`). Each is followed by `have ` or `deal `.
pub(super) static PRE_FLAG_SUBJECTS: &[(&str, u64)] = &[
    ("axe attacks ", AXE),
    ("bow attacks ", BOW),
    ("claw attacks ", CLAW),
    ("dagger attacks ", DAGGER),
    ("staff attacks ", STAFF),
    ("sword attacks ", SWORD),
    ("wand attacks ", WAND),
    ("unarmed attacks ", UNARMED),
    ("attacks with one handed weapons ", WEAPON_1H),
    ("attacks with two handed weapons ", WEAPON_2H),
    ("mace or sceptre attacks ", MACE),
    ("attacks with melee weapons ", WEAPON_MELEE),
    ("attacks with ranged weapons ", WEAPON_RANGED),
    ("attacks ", ATTACK),
    ("spells ", SPELL),
];

/// Prefix phrases that need no verb (`preFlagList`).
pub(super) static PRE_FLAGS: &[F] = &[
    F::flag("left ring slot: ").tags(&[TagSpec::SlotNumber(1)]),
    F::flag("right ring slot: ").tags(&[TagSpec::SlotNumber(2)]),
    F::flag("attack damage ").flags(ATTACK),
    F::flag("hits deal ").keywords(KW_HIT),
    F::flag("spells cast by totems have ")
        .flags(SPELL)
        .keywords(KW_TOTEM),
    F::flag("attacks used by totems have ")
        .flags(ATTACK)
        .keywords(KW_TOTEM),
    F::flag("brand skills have ").tags(BRAND_SKILL),
    F::flag("brand skills deal ").tags(BRAND_SKILL),
    F::flag("melee weapon damage").flags(WEAPON_MELEE),
    F::flag("deal "),
    F::flag("auras from your skills grant ").aura(AuraWrap::ExtraAuraEffect),
    F::flag("auras grant ").aura(AuraWrap::ExtraAuraEffect),
    F::flag("you and nearby allies have ").aura(AuraWrap::PlayerAndAllies),
    F::flag("you and nearby allies gain ").aura(AuraWrap::PlayerAndAllies),
    F::flag("you and nearby allies deal ").aura(AuraWrap::PlayerAndAllies),
    F::flag("you and nearby allies ").aura(AuraWrap::PlayerAndAllies),
    F::flag("nearby enemies have ").aura(AuraWrap::EnemyModifier),
    F::flag("nearby enemies deal ").aura(AuraWrap::EnemyModifier),
    F::flag("socketed gems deal ").aura(AuraWrap::SocketedSkill),
    F::flag("socketed gems have ").aura(AuraWrap::SocketedSkill),
    F::flag("socketed skills deal ").aura(AuraWrap::SocketedSkill),
    F::flag("socketed skills have ").aura(AuraWrap::SocketedSkill),
    F::flag("socketed spells have ").aura(AuraWrap::SocketedKeyword("spell")),
    F::flag("socketed attacks have ").aura(AuraWrap::SocketedKeyword("attack")),
    F::flag("nearby allies have ").aura(AuraWrap::OnlyAllies),
    F::flag("nearby allies gain ").aura(AuraWrap::OnlyAllies),
    F::flag("nearby allies deal ").aura(AuraWrap::OnlyAllies),
    F::flag("minions have ").aura(AuraWrap::MinionModifier),
    F::flag("minions deal ").aura(AuraWrap::MinionModifier),
    F::flag("minions ").aura(AuraWrap::MinionModifier),
    F::flag("golems have ")
        .aura(AuraWrap::MinionModifier)
        .tags(GOLEM_SKILL),
    F::flag("golems deal ")
        .aura(AuraWrap::MinionModifier)
        .tags(GOLEM_SKILL),
    F::flag("summoned golems have ")
        .aura(AuraWrap::MinionModifier)
        .tags(GOLEM_SKILL),
    F::flag("summoned golems deal ")
        .aura(AuraWrap::MinionModifier)
        .tags(GOLEM_SKILL),
    F::flag("skills that have dealt a critical strike in the past 8 seconds deal ")
        .tags(&[TagSpec::Cond("CritInPast8Sec")]),
    F::flag("projectile attack skills have ").tags(RANGED_ATTACK_SKILL),
    F::flag("projectile attack skills deal ").tags(RANGED_ATTACK_SKILL),
    F::flag("aura skills have ").tags(AURA_SKILL),
    F::flag("aura skills deal ").tags(AURA_SKILL),
    F::flag("melee skills have ").tags(MELEE_SKILL),
    F::flag("melee skills deal ").tags(MELEE_SKILL),
    F::flag("skills fire "),
    F::flag("skills have "),
    F::flag("skills deal "),
    F::flag("skills gain "),
];

/// Prefix phrases that set keyword (and optional mod) flags, each followed by `have ` or `deal `.
pub(super) static PRE_KEYWORD_SUBJECTS: &[(&str, u64, u64, bool)] = &[
    ("attack skills ", 0, KW_ATTACK, false),
    ("spell skills ", 0, KW_SPELL, false),
    ("lightning skills ", 0, KW_LIGHTNING, true),
    ("lightning spells ", SPELL, KW_LIGHTNING, true),
    ("cold skills ", 0, KW_COLD, true),
    ("cold spells ", SPELL, KW_COLD, true),
    ("fire skills ", 0, KW_FIRE, true),
    ("fire spells ", SPELL, KW_FIRE, true),
    ("chaos skills ", 0, KW_CHAOS, true),
];

/// Returns `(flags, keywords, length)` of the pre-flag subject and verb that start `line`.
pub(super) fn pre_flag_subject(line: &str) -> Option<(u64, u64, usize)> {
    // Only `spells` and elemental skill/spell prefixes skip the article (`[hd][ae][va][el] a? ?`).
    let verb_len = |rest: &str, skips_article: bool| {
        ["have ", "deal "]
            .into_iter()
            .find(|v| rest.starts_with(v))
            .map(|verb| {
                let article = skips_article && rest[verb.len()..].starts_with("a ");
                verb.len() + if article { 2 } else { 0 }
            })
    };
    let flags = PRE_FLAG_SUBJECTS.iter().find_map(|(subject, flags)| {
        let rest = line.strip_prefix(subject)?;
        let used = subject.len() + verb_len(rest, *subject == "spells ")?;
        Some((*flags, 0, used))
    });
    flags.or_else(|| {
        PRE_KEYWORD_SUBJECTS
            .iter()
            .find_map(|(subject, flags, keywords, skips_article)| {
                let rest = line.strip_prefix(subject)?;
                let used = subject.len() + verb_len(rest, *skips_article)?;
                Some((*flags, *keywords, used))
            })
    })
}
