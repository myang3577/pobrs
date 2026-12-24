//! A small synthetic `PoE` 2 game. Every weight is 1, as in the client.

use pob_core::Game;
use pob_data_gen::crafting::{
    BoneDef, CraftingData, CurrencyDef, EssenceDef, EssenceOutcome, EssenceUse, OmenDef,
};
use pob_data_gen::game_data::{AffixSource, AffixType, BaseItemDef, ItemAffixDef};
use serde_json::{Value, from_value};

use crate::Crafting;
use crate::item::{CraftItem, ItemMod, ModKind, Rarity};
use crate::method::NotUsable;
use crate::poe2::Method;
use crate::pool::AffixId;
use crate::sampler::Sampler;
use crate::step::Step;
use crate::tests::fixtures::{TestMod, affix, affix_def, rules};

pub(super) type TestError = Box<dyn std::error::Error>;
pub(super) type TestResult = Result<(), TestError>;

pub(super) const RING: u32 = 0;
pub(super) const RUBY: u32 = 1;
pub(super) const CHARM: u32 = 2;
pub(super) const QUARTERSTAFF: u32 = 3;
pub(super) const HELMET: u32 = 4;

const ITEMS: u32 = 20_000;

const P: AffixType = AffixType::Prefix;
const S: AffixType = AffixType::Suffix;
const ON_RING: &[(&str, u32)] = &[("ring", 1), ("default", 0)];
const ON_JEWEL: &[(&str, u32)] = &[("jewel", 1), ("default", 0)];

const fn tagged(
    id: &'static str,
    kind: AffixType,
    level: u16,
    weights: &'static [(&'static str, u32)],
    tags: &'static [&'static str],
) -> TestMod {
    TestMod {
        level,
        tags,
        ..affix(id, kind, id, weights)
    }
}

/// Ring prefixes: Life1, Life2 (level 50, same family), Mana, Fire. Ring suffixes: Cold, Speed,
/// Caster (level 40), and `FireRes`, which shares the tag `fire` with Fire.
const EXPLICIT: &[TestMod] = &[
    TestMod {
        family: "Life",
        ..tagged("Life1", P, 1, ON_RING, &["life"])
    },
    TestMod {
        family: "Life",
        ..tagged("Life2", P, 50, ON_RING, &["life"])
    },
    tagged("Mana", P, 1, ON_RING, &[]),
    tagged("Fire", P, 1, ON_RING, &["fire"]),
    tagged("Cold", S, 1, ON_RING, &["cold"]),
    tagged("Speed", S, 1, ON_RING, &["attack"]),
    tagged("Caster", S, 40, ON_RING, &["caster"]),
    tagged("FireRes", S, 1, ON_RING, &["fire", "resistance"]),
];

const JEWEL: &[TestMod] = &[
    tagged("JewelLife", P, 1, ON_JEWEL, &["life"]),
    tagged("JewelMana", P, 1, ON_JEWEL, &["mana"]),
    tagged("JewelFire", P, 1, ON_JEWEL, &["fire"]),
    tagged("JewelCold", S, 1, ON_JEWEL, &["cold"]),
    tagged("JewelSpeed", S, 1, ON_JEWEL, &["attack"]),
    tagged("JewelCaster", S, 1, ON_JEWEL, &["caster"]),
];

/// Ulaman has a prefix and a suffix, Kurgal has only a suffix.
const DESECRATED: &[TestMod] = &[
    tagged("UlamanPrefix", P, 65, ON_RING, &["ulaman_mod"]),
    tagged("UlamanSuffix", S, 65, ON_RING, &["ulaman_mod"]),
    tagged("KurgalSuffix", S, 65, ON_RING, &["kurgal_mod"]),
];

const CORRUPTED: &[TestMod] = &[
    tagged("RingEnchant1", AffixType::Corrupted, 1, ON_RING, &[]),
    tagged("RingEnchant2", AffixType::Corrupted, 1, ON_RING, &[]),
    tagged("JewelEnchant", AffixType::Corrupted, 1, ON_JEWEL, &[]),
];

/// Modifiers of items. The id has the item and, for the Liquid Emotions, the jewel before it.
const GUARANTEED: &[(&str, AffixSource, TestMod)] = &[
    (
        "EssenceStrong:Strong",
        AffixSource::Essence,
        tagged("Strong", P, 72, &[], &[]),
    ),
    (
        "EssenceLesser:Mana",
        AffixSource::Essence,
        tagged("Mana", P, 1, &[], &[]),
    ),
    (
        "EmotionOne:Ruby:EmotionPrefix",
        AffixSource::Emotion,
        tagged("EmotionPrefix", P, 1, &[], &[]),
    ),
    (
        "EmotionTwo:Ruby:EmotionLeft",
        AffixSource::Emotion,
        tagged("EmotionLeft", P, 1, &[], &[]),
    ),
    (
        "EmotionTwo:Ruby:EmotionRight",
        AffixSource::Emotion,
        tagged("EmotionRight", S, 1, &[], &[]),
    ),
    (
        "EmotionLock:Ruby:EmotionRoom",
        AffixSource::Emotion,
        tagged("EmotionRoom", P, 1, &[], &[]),
    ),
    (
        "EmotionOne:Sapphire:EmotionOther",
        AffixSource::Emotion,
        tagged("EmotionOther", P, 1, &[], &[]),
    ),
];

const OMENS: &[&str] = &[
    "OmenOnChaosLowestLevelMod",
    "OmenOnChaosPrefix",
    "OmenOnChaosSuffix",
    "OmenOnAlchemyMaximumPrefixes",
    "OmenOnAlchemyMaximumSuffixes",
    "OmenOnRegalPrefix",
    "OmenOnRegalSuffix",
    "OmenOnRegalAddExistingModType",
    "OmenOnExaltAddTwoMods",
    "OmenOnExaltAddPrefixes",
    "OmenOnExaltAddSuffixes",
    "OmenOnExaltAddExistingModType",
    "OmenOnExaltConsumeQuality",
    "OmenOnAnnulRemoveTwoMods",
    "OmenOnAnnulRemovePrefixes",
    "OmenOnAnnulRemoveSuffixes",
    "OmenOnAnnulRemoveAbyssMod",
    "OmenOnPerfectEssencePrefix",
    "OmenOnPerfectEssenceSuffix",
    "OmenOnAbyssAddPrefixes",
    "OmenOnAbyssAddSuffixes",
    "OmenOnAbyssLichTypeMod1",
    "OmenOnAbyssLichTypeMod2",
    "OmenOnAbyssLichTypeMod3",
    "OmenOnAbyssRerollOptions",
    "OmenOnAbyssVeilAllAndCorrupt",
];

/// Id, action, and lowest modifier level.
const CURRENCIES: &[(&str, &str, u16)] = &[
    ("Transmute", "transmute_to_magic", 0),
    ("Transmute2", "transmute_to_magic", 44),
    ("Augment", "add_mod_to_magic", 0),
    ("Alchemy", "transmute_to_rare", 0),
    ("Regal", "upgrade_magic_to_rare", 0),
    ("Exalt", "add_mod_to_rare", 0),
    ("Exalt2", "add_mod_to_rare", 35),
    ("Chaos", "reroll", 0),
    ("Annul", "remove_random_mod", 0),
    ("Fracture", "fracture_random_mod", 0),
    ("Vaal", "corrupt_item", 0),
    ("Divine", "reroll_mod_values", 0),
    ("EmotionOne", "use_liquid_emotion", 0),
    ("EmotionTwo", "use_liquid_emotion", 0),
    ("EmotionLock", "use_liquid_emotion_then_fracture", 0),
];

fn defs() -> Vec<ItemAffixDef> {
    let tables = [
        (AffixSource::Explicit, EXPLICIT),
        (AffixSource::Jewel, JEWEL),
        (AffixSource::Desecrated, DESECRATED),
        (AffixSource::Corrupted, CORRUPTED),
    ];
    let pools = tables.into_iter().flat_map(|(source, mods)| {
        mods.iter().map(move |test_mod| ItemAffixDef {
            source,
            ..affix_def(test_mod)
        })
    });
    let guaranteed = GUARANTEED
        .iter()
        .map(|(id, source, test_mod)| ItemAffixDef {
            id: (*id).to_owned(),
            source: *source,
            allowed_types: id
                .split(':')
                .nth(1)
                .map(str::to_owned)
                .into_iter()
                .collect(),
            lines: match test_mod.id {
                "EmotionRoom" => vec!["+1 Suffix Modifier allowed".to_owned()],
                id => vec![id.to_owned()],
            },
            ..affix_def(test_mod)
        });
    pools.chain(guaranteed).collect()
}

fn essence(id: &str, usage: EssenceUse, class: &str, mods: &[(&str, u32)]) -> EssenceDef {
    EssenceDef {
        base_id: id.to_owned(),
        name: id.to_owned(),
        usage,
        max_mod_level: None,
        outcomes: vec![EssenceOutcome {
            item_classes: vec![class.to_owned()],
            mods: mods
                .iter()
                .map(|&(id, weight)| (id.to_owned(), weight))
                .collect(),
            only_spawnable: false,
        }],
    }
}

fn bone(id: &str, classes: &[&str]) -> BoneDef {
    BoneDef {
        base_id: id.to_owned(),
        name: id.to_owned(),
        item_classes: classes.iter().map(|&class| class.to_owned()).collect(),
        max_item_level: None,
        min_mod_level: 0,
        tag: None,
    }
}

fn data() -> CraftingData {
    let all = || {
        let pools = [EXPLICIT, JEWEL, DESECRATED, CORRUPTED]
            .into_iter()
            .flatten();
        pools.chain(GUARANTEED.iter().map(|(_, _, test_mod)| test_mod))
    };
    let mut data = rules(Game::Poe2, &[]);
    for test_mod in all() {
        data.mods
            .extend(rules(Game::Poe2, std::slice::from_ref(test_mod)).mods);
    }
    data.currencies = CURRENCIES
        .iter()
        .map(|&(id, action, min_mod_level)| CurrencyDef {
            base_id: id.to_owned(),
            name: id.to_owned(),
            action: action.to_owned(),
            description: String::new(),
            min_mod_level,
        })
        .collect();
    data.omens = OMENS
        .iter()
        .map(|&id| OmenDef {
            base_id: id.to_owned(),
            name: id.to_owned(),
            description: String::new(),
            disabled: false,
        })
        .collect();
    let mut spawnable = essence(
        "EssenceSpawnable",
        EssenceUse::UpgradeMagic,
        "Rings",
        &[("JewelLife", 1), ("Fire", 1)],
    );
    spawnable.outcomes[0].only_spawnable = true;
    data.essences = vec![
        spawnable,
        essence(
            "EssenceLesser",
            EssenceUse::UpgradeMagic,
            "Rings",
            &[("Mana", 1)],
        ),
        essence(
            "EssenceStrong",
            EssenceUse::ReplaceOnRare,
            "Rings",
            &[("Strong", 1)],
        ),
        essence(
            "EssenceMixed",
            EssenceUse::ReplaceOnRare,
            "Rings",
            &[("Strong", 50), ("Speed", 150)],
        ),
        essence(
            "EssenceStaves",
            EssenceUse::UpgradeMagic,
            "Staves",
            &[("Strong", 1)],
        ),
        essence(
            "EssenceMissing",
            EssenceUse::ReplaceOnRare,
            "Rings",
            &[("NoSuchMod", 1)],
        ),
    ];
    data.bones = vec![
        bone("Bone", &["Rings", "Helmets"]),
        BoneDef {
            max_item_level: Some(64),
            ..bone("BoneLow", &["Rings"])
        },
        BoneDef {
            min_mod_level: 40,
            ..bone("BoneHigh", &["Rings"])
        },
        BoneDef {
            tag: Some("no_such_tag".to_owned()),
            ..bone("BoneTagged", &["Rings"])
        },
    ];
    data
}

/// The game.
pub(super) fn crafting() -> Result<Crafting, TestError> {
    let base = |name: &str, item_type: &str, tag: &str| -> Result<BaseItemDef, TestError> {
        Ok(from_value(pob_fixtures::item_base(
            name,
            item_type,
            &[tag],
        ))?)
    };
    let mut quarterstaff: Value = pob_fixtures::item_base("Quarterstaff", "Staff", &["warstaff"]);
    quarterstaff["sub_type"] = "Warstaff".into();
    let bases = [
        base("Test Ring", "Ring", "ring")?,
        base("Ruby", "Jewel", "jewel")?,
        base("Test Charm", "Charm", "charm")?,
        from_value(quarterstaff)?,
        base("Test Helmet", "Helmet", "armour")?,
    ];
    Ok(Crafting::new(
        data(),
        &bases,
        &from_value(pob_fixtures::item_types("poe2"))?,
        &defs(),
    )?)
}

/// The first modifier with the client id `id`, which is the one of the pool if there is one.
pub(super) fn id_of(crafting: &Crafting, id: &str) -> AffixId {
    let ids = crafting.affixes_with_mod_id(id);
    ids.first().copied().unwrap_or(AffixId(u32::MAX))
}

/// An item with modifiers. `~` before an id makes the modifier desecrated, `+` crafted, and `!`
/// before both fractured.
pub(super) fn item(crafting: &Crafting, base: u32, rarity: Rarity, mods: &[&str]) -> CraftItem {
    let known = |text: &&str| {
        let (fractured, text) = match text.strip_prefix('!') {
            Some(text) => (true, text),
            None => (false, *text),
        };
        let (kind, id) = match text.split_at(1) {
            ("~", id) => (ModKind::Desecrated, id),
            ("+", id) => (ModKind::Crafted, id),
            _ => (ModKind::Rolled, text),
        };
        let affix = id_of(crafting, id);
        let slot = crafting.affix(affix).slot()?;
        Some(ItemMod::Known {
            affix,
            slot,
            kind,
            fractured,
        })
    };
    CraftItem {
        rarity,
        mods: mods.iter().filter_map(known).collect(),
        ..CraftItem::new(base, 100)
    }
}

fn owned(omens: &[&str]) -> Vec<String> {
    omens.iter().map(|&omen| omen.to_owned()).collect()
}

pub(super) fn currency(id: &str, omens: &[&str]) -> Method {
    Method::Currency {
        base_id: id.to_owned(),
        omens: owned(omens),
    }
}

pub(super) fn essence_of(id: &str, omens: &[&str]) -> Method {
    Method::Essence {
        base_id: id.to_owned(),
        omens: owned(omens),
    }
}

pub(super) fn bone_of(id: &str, omens: &[&str]) -> Method {
    Method::Bone {
        base_id: id.to_owned(),
        omens: owned(omens),
    }
}

pub(super) fn emotion(id: &str) -> Method {
    Method::Emotion {
        base_id: id.to_owned(),
    }
}

pub(super) fn steps(
    crafting: &Crafting,
    item: &CraftItem,
    method: &Method,
) -> Result<Vec<Step>, NotUsable> {
    let method = crate::method::Method::Poe2(method.clone());
    crafting.steps(item, &method, &crafting.equal_assumptions())
}

/// Whether `item` has the modifier `id`.
pub(super) fn has(crafting: &Crafting, item: &CraftItem, id: &str) -> bool {
    let ids = crafting.affixes_with_mod_id(id);
    item.affixes()
        .chain(item.implicits.iter().copied())
        .any(|affix| ids.contains(&affix))
}

/// Uses `method` on many copies of `item`, and fails when the share of the results that `hit`
/// accepts is more than 5 standard errors from `chance`. A reveal keeps the modifier `wanted` when
/// it shows it.
pub(super) fn assert_chance(
    crafting: &Crafting,
    item: &CraftItem,
    method: &Method,
    wanted: &str,
    chance: f64,
    hit: impl Fn(&CraftItem) -> bool,
) -> TestResult {
    let steps = steps(crafting, item, method).map_err(|reason| reason.to_string())?;
    let wanted = crafting.affixes_with_mod_id(wanted);
    let choose = |_: &CraftItem, shown: &[AffixId]| {
        let at = shown.iter().position(|affix| wanted.contains(affix));
        at.unwrap_or(0)
    };
    let mut sampler = Sampler::new(crafting, 11);
    let mut hits = 0;
    for _ in 0..ITEMS {
        let mut result = item.clone();
        sampler.apply(&mut result, &steps, &choose);
        assert!(crafting.is_valid(&result), "{result:?}");
        hits += u32::from(hit(&result));
    }
    let share = f64::from(hits) / f64::from(ITEMS);
    let error = (chance * (1.0 - chance) / f64::from(ITEMS)).sqrt();
    assert!(
        (share - chance).abs() <= 5.0f64.mul_add(error, 1e-9),
        "{method:?}: {share} is not {chance}"
    );
    Ok(())
}

/// Like [`assert_chance`] for the chance that the result has `id`.
pub(super) fn assert_adds(
    crafting: &Crafting,
    item: &CraftItem,
    method: &Method,
    id: &str,
    chance: f64,
) -> TestResult {
    assert_chance(crafting, item, method, id, chance, |result| {
        has(crafting, result, id)
    })
}
