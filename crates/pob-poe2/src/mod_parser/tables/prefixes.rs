//! Phrases at the start of a line.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::capitalize;
use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, any_condition, at_least, condition, enemy_condition, item_condition, multiplier,
    own_condition, skill_id, skill_type, slot_number, socketed_in, stats_at_least,
};

phrases! {
    pub(in crate::mod_parser) static PREFIXES |c| {
        "^axe attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::AXE),
        "^axe or sword attacks [hd][ae][va][el] " =>
            Scope::default().tag(ModTag::ModFlagOr { mod_flags: ModFlags::AXE | ModFlags::SWORD }),
        "^bow attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::BOW),
        "^claw attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::CLAW),
        "^claw or dagger attacks [hd][ae][va][el] " => Scope::default()
            .tag(ModTag::ModFlagOr { mod_flags: ModFlags::CLAW | ModFlags::DAGGER }),
        "^dagger attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::DAGGER),
        "^staff attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::STAFF),
        "^sword attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::SWORD),
        "^sword skills [hd][ae][va][el] " => Scope::default().flags(ModFlags::SWORD),
        "^wand attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::WAND),
        "^unarmed attacks [hd][ae][va][el] " => Scope::default().flags(ModFlags::UNARMED),
        "^attacks with one[ %-]handed weapons [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_1H),
        "^attacks with two handed weapons [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_2H),
        "^attacks with melee weapons [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_MELEE),
        "^melee weapon hits [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_MELEE | ModFlags::HIT),
        "^attacks with one handed melee weapons [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_1H | ModFlags::POE2_WEAPON_MELEE),
        "^attacks with two handed melee weapons [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_2H | ModFlags::POE2_WEAPON_MELEE),
        "^attacks with ranged weapons [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::POE2_WEAPON_RANGED),
        "^attack damage " => Scope::default().flags(ModFlags::ATTACK),
        "^thorns damage has " => Scope::default().flags(ModFlags::THORNS),
        "^hits deal " => Scope::default().keywords(KeywordFlags::HIT),
        "^melee weapon damage" => Scope::default().flags(ModFlags::POE2_WEAPON_MELEE),
        "^deal " => Scope::default(),
        "^causes " => Scope::default(),
        "^critical hits deal " => Scope::default().tag(condition("CriticalStrike")),
        "^poisons you inflict with critical hits have " => Scope::default()
            .keywords(KeywordFlags::POISON | KeywordFlags::MATCH_ALL)
            .tag(condition("CriticalStrike")),
        "^minions " => Scope::default().for_minions(),
        "^minions [cthd][ae][ukva][sel]e? " => Scope::default().for_minions(),
        "^while a unique enemy is in your presence, minions [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(enemy_condition("RareOrUnique")),
        "^while a pinnacle atlas boss is in your presence, minions [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(enemy_condition("PinnacleBoss")),
        "^minions leech " => Scope::default().for_minions(),
        "^minions' attacks deal " => Scope::default().for_minions().flags(ModFlags::ATTACK),
        "^undead minions [thd][ae][kva][el] " =>
            Scope::default().for_minions().outer_tag(skill_type("CreatesUndeadMinion")),
        "^golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(skill_type("Golem")),
        "^summoned golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(skill_type("Golem")),
        "^golem skills have " => Scope::default().tag(skill_type("Golem")),
        "^non%-minion skills have " => Scope::default().tag(skill_type("Minion").negated()),
        "^zombies [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Zombie"])),
        "^raised zombies [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Zombie"])),
        "^skeletons [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Skeletons"])),
        "^raging spirits [hd][ae][va][el] " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Raging Spirit"])),
        "^summoned raging spirits [hd][ae][va][el] " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Raging Spirit"])),
        "^spectres [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Raise Spectre"])),
        "^chaos golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Chaos Golem"])),
        "^summoned chaos golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Chaos Golem"])),
        "^flame golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Flame Golem"])),
        "^summoned flame golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Flame Golem"])),
        "^ice golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Ice Golem"])),
        "^summoned ice golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Ice Golem"])),
        "^lightning golems [hd][ae][va][el] " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Lightning Golem"])),
        "^summoned lightning golems [hd][ae][va][el] " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Lightning Golem"])),
        "^stone golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Stone Golem"])),
        "^summoned stone golems [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Stone Golem"])),
        "^summoned carrion golems [hd][ae][va][el] " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Carrion Golem"])),
        "^summoned skitterbots [hd][ae][va][el] " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Summon Carrion Golem"])),
        "^blink arrow and blink arrow clones [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Blink Arrow"])),
        "^mirror arrow and mirror arrow clones [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Mirror Arrow"])),
        "^animated weapons [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Animate Weapon"])),
        "^animated guardians? deals? " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Animate Guardian"])),
        "^summoned holy relics [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Holy Relic"])),
        "^summoned reaper [dh][ea][as]l?s? " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Reaper"])),
        "^summoned arbalists [hgdf][aei][vair][eln] " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Arbalists"])),
        "^summoned arbalists' attacks have " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Summon Arbalists"])),
        "^herald skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Herald")),
        "^shapeshift skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Shapeshift")),
        "^agony crawler deals " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Herald of Agony"])),
        "^summoned agony crawler fires " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Herald of Agony"])),
        "^sentinels of purity deal " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Herald of Purity"])),
        "^summoned sentinels of absolution have " =>
            Scope::default().for_minions().outer_tag(ModTag::skill_name(&["Absolution"])),
        "^summoned sentinels have " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Herald of Purity", "Dominating Blow", "Absolution"])),
        "^raised zombies' slam attack has " =>
            Scope::default().for_minions().tag(skill_id("ZombieSlam")),
        "^raised spectres, raised zombies, and summoned skeletons have " => Scope::default()
            .for_minions()
            .outer_tag(ModTag::skill_name(&["Raise Spectre", "Raise Zombie", "Summon Skeletons"])),
        "^companions [hd][ae][va][el] " =>
            Scope::default().for_minions().outer_tag(skill_type("CreatesCompanion")),
        "^companions " => Scope::default().for_minions().outer_tag(skill_type("CreatesCompanion")),
        "^attacks used by totems have " =>
            Scope::default().flags(ModFlags::ATTACK).keywords(KeywordFlags::TOTEM),
        "^spells cast by totems [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::SPELL).keywords(KeywordFlags::TOTEM),
        "^skills used by totems [hd][ae][va][el] " =>
            Scope::default().keywords(KeywordFlags::TOTEM),
        "^trap and mine damage " =>
            Scope::default().keywords(KeywordFlags::TRAP | KeywordFlags::MINE),
        "^skills used by traps [hgd][ae][via][enl] " =>
            Scope::default().keywords(KeywordFlags::TRAP),
        "^skills which throw traps ([hgd][ae][via][enl])? " =>
            Scope::default().keywords(KeywordFlags::TRAP),
        "^skills used by mines [hgd][ae][via][enl] " =>
            Scope::default().keywords(KeywordFlags::MINE),
        "^skills which throw mines ([hgd][ae][via][enl])? " =>
            Scope::default().keywords(KeywordFlags::MINE),
        "^attacks with this weapon " =>
            Scope::default().tag(condition("{Hand}Attack")).tag(skill_type("Attack")),
        "^attacks with this weapon [hd][ae][va][el] " =>
            Scope::default().tag(condition("{Hand}Attack")).tag(skill_type("Attack")),
        "^hits with this weapon [hd][ae][va][el] " => Scope::default()
            .flags(ModFlags::HIT)
            .tag(condition("{Hand}Attack"))
            .tag(skill_type("Attack")),
        "^attacks [ghd][ae][iva][eln] " => Scope::default().flags(ModFlags::ATTACK),
        "^attacks using your weapons [ghd][ae][iva][eln] " =>
            Scope::default().flags(ModFlags::ATTACK).tag(skill_type("NonWeaponAttack").negated()),
        "^attacks used by ballistas [hd][ae][va][el] " => Scope::default()
            .flags(ModFlags::ATTACK)
            .keywords(KeywordFlags::TOTEM)
            .tag(condition("BallistaSkill")),
        "^attack skills [hd][ae][va][el] " => Scope::default().keywords(KeywordFlags::ATTACK),
        "^spells [hgdf][aei][ivar][nel] a? ?" => Scope::default().flags(ModFlags::SPELL),
        "^spells which cost life gain " => Scope::default()
            .keywords(KeywordFlags::SPELL)
            .tag(stats_at_least(&["LifeCost", "LifePerSecondCost"], 1.0)),
        "^spell skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Spell")),
        "^spell hits [ghd][ae][iva][eln] " =>
            Scope::default().flags(ModFlags::HIT).keywords(KeywordFlags::SPELL),
        "^offering skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Offering")),
        "^projectile attack skills [hd][ae][va][el] " =>
            Scope::default().tag(skill_type("RangedAttack")),
        "^projectiles from attacks [hd][ae][va][el] " =>
            Scope::default().tag(skill_type("RangedAttack")),
        "^arrows [hd][ae][va][el] " =>
            Scope::default().tag(ModTag::KeywordFlagAnd { keyword_flags: KeywordFlags::ARROW }),
        "^bow skills [hdf][aei][var][el] " => Scope::default().keywords(KeywordFlags::BOW),
        "^projectiles [hdf][aei][var][el] " => Scope::default().flags(ModFlags::PROJECTILE),
        "^grenade skills [hdf][aei][var][el] " => Scope::default().tag(skill_type("Grenade")),
        "^detonator skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Detonator")),
        "^melee attacks have " => Scope::default().flags(ModFlags::MELEE),
        "^movement attack skills have " =>
            Scope::default().flags(ModFlags::ATTACK).keywords(KeywordFlags::MOVEMENT),
        "^travel skills have " => Scope::default().tag(skill_type("Travel")),
        "^link skills have " => Scope::default().tag(skill_type("Link")),
        "^lightning skills [hd][ae][va][el] a? ?" =>
            Scope::default().keywords(KeywordFlags::LIGHTNING),
        "^lightning spells [hd][ae][va][el] a? ?" =>
            Scope::default().keywords(KeywordFlags::LIGHTNING).flags(ModFlags::SPELL),
        "^cold skills [hd][ae][va][el] a? ?" => Scope::default().keywords(KeywordFlags::COLD),
        "^cold spells [hd][ae][va][el] a? ?" =>
            Scope::default().keywords(KeywordFlags::COLD).flags(ModFlags::SPELL),
        "^fire skills [hd][ae][va][el] a? ?" => Scope::default().keywords(KeywordFlags::FIRE),
        "^fire spells [hd][ae][va][el] a? ?" =>
            Scope::default().keywords(KeywordFlags::FIRE).flags(ModFlags::SPELL),
        "^chaos skills [hd][ae][va][el] a? ?" => Scope::default().keywords(KeywordFlags::CHAOS),
        "^vaal skills [hd][ae][va][el] " => Scope::default().keywords(KeywordFlags::VAAL),
        "^brand skills [hd][ae][va][el] " => Scope::default().keywords(KeywordFlags::BRAND),
        "^channelling skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Channel")),
        "^curse skills [hd][ae][va][el] " => Scope::default().keywords(KeywordFlags::CURSE),
        "^hex skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Hex")),
        "^mark skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Mark")),
        "^melee skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Melee")),
        "^melee attack skills [hd][ae][va][el] " =>
            Scope::default().tag(skill_type("Melee")).tag(skill_type("Attack")),
        "^guard skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Guard")),
        "^banner skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Banner")),
        "^nova spells [hd][ae][va][el] " => Scope::default().tag(skill_type("Nova")),
        "^area skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Area")),
        "^aura skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Aura")),
        "^prismatic skills [hd][ae][va][el] " => Scope::default().tag(skill_type("RandomElement")),
        "^retaliation skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Retaliation")),
        "^meta skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Meta")),
        "^invocated skills [hd][ae][va][el] " => Scope::default().tag(condition("InvocationSkill")),
        "^invocated spells [hd][ae][va][el] " =>
            Scope::default().keywords(KeywordFlags::SPELL).tag(condition("InvocationSkill")),
        "^slam skills [hd][ae][va][el] " => Scope::default().tag(skill_type("Slam")),
        "^warcry skills have " => Scope::default().tag(skill_type("Warcry")),
        "^non%-curse aura skills have " =>
            Scope::default().tag(skill_type("Aura")).tag(skill_type("AppliesCurse").negated()),
        "^non%-channelling skills have " => Scope::default().tag(skill_type("Channel").negated()),
        "^non%-channelling spells " =>
            Scope::default().keywords(KeywordFlags::SPELL).tag(skill_type("Channel").negated()),
        "^non%-channelling spells [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::SPELL).tag(skill_type("Channel").negated()),
        "^non%-vaal skills deal " => Scope::default().tag(skill_type("Vaal").negated()),
        "^bolts fired by crossbow attacks [hd][ae][va][el] " =>
            Scope::default().flags(ModFlags::CROSSBOW).tag(skill_type("CrossbowSkill")),
        "^skills [hgdf][aei][vari][eln] " => Scope::default(),
        "^triggered spells [hd][ae][va][el] " =>
            Scope::default().keywords(KeywordFlags::SPELL).tag(skill_type("Triggered")),
        "^totems have " => Scope::default().keywords(KeywordFlags::TOTEM),
        "^persistent buffs have " =>
            Scope::default().tag(skill_type("Persistent")).tag(skill_type("Buff")),
        "^left ring slot: " => Scope::default().tag(slot_number(1)),
        "^right ring slot: " => Scope::default().tag(slot_number(2)),
        "^socketed gems [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}")),
        "^socketed skills [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}")),
        "^socketed travel skills [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("travel")),
        "^socketed warcry skills [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("warcry")),
        "^socketed attacks [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("attack")),
        "^socketed spells [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("spell")),
        "^socketed curse gems [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("curse")),
        "^socketed melee gems [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("melee")),
        "^socketed golem gems [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("golem")),
        "^socketed golem skills [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("golem")),
        "^socketed golem skills have minions " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("golem")),
        "^socketed vaal skills [hgd][ae][via][enl] " =>
            Scope::default().for_skill(socketed_in("{SlotName}").keyword("vaal")),
        "^socketed projectile spells [hgdf][aei][viar][enl] " => Scope::default()
            .for_skill(socketed_in("{SlotName}"))
            .tag(skill_type("Projectile"))
            .tag(skill_type("Spell")),
        "^enemies withered by you [th]a[vk]e " =>
            Scope::default().tag(at_least("WitheredStack", 1.0)).for_enemies(),
        "^enemies (%a+) by you take " =>
            Scope::default().tag(condition(&capitalize(c.text(1)))).for_enemies().suffix("Taken"),
        "^enemies (%a+) by " =>
            Scope::default().tag(condition(&capitalize(c.text(1)))).for_enemies(),
        "^enemies (%a+) by you have " =>
            Scope::default().tag(condition(&capitalize(c.text(1)))).for_enemies(),
        "^enemies you (%a+) have " =>
            Scope::default().tag(condition(&capitalize(c.text(1)))).for_enemies(),
        "^while a pinnacle atlas boss is in your presence, enemies you've hit recently have " =>
            Scope::default()
                .outer_tag(condition("HitRecently"))
                .outer_tag(enemy_condition("PinnacleBoss"))
                .for_enemies(),
        "^while a unique enemy is in your presence, enemies you've hit recently have " =>
            Scope::default()
                .outer_tag(condition("HitRecently"))
                .outer_tag(enemy_condition("RareOrUnique"))
                .for_enemies(),
        "^enemies you've hit recently have " =>
            Scope::default().outer_tag(condition("HitRecently")).for_enemies(),
        "^hits against enemies (%a+) by you have " =>
            Scope::default().tag(enemy_condition(&capitalize(c.text(1)))),
        "^enemies shocked or frozen by you take " => Scope::default()
            .tag(any_condition(&["Shocked", "Frozen"]))
            .for_enemies()
            .suffix("Taken"),
        "^enemies affected by your spider's webs [thd][ae][avk][el] " =>
            Scope::default().tag(at_least("Spider's WebStack", 1.0)).for_enemies(),
        "^enemies you curse take " =>
            Scope::default().tag(condition("Cursed")).for_enemies().suffix("Taken"),
        "^enemies you curse " => Scope::default().tag(condition("Cursed")).for_enemies(),
        "^targets cursed by you [hgd][ae][via][enl] " =>
            Scope::default().tag(condition("Cursed")).for_enemies(),
        "^enemies you electrocute have " =>
            Scope::default().tag(condition("Electrocuted")).for_enemies(),
        "^nearby enemies take " => Scope::default().suffix("Taken").for_enemies(),
        "^nearby enemies have " => Scope::default().for_enemies(),
        "^nearby enemies deal " => Scope::default().for_enemies(),
        "^nearby enemies'? " => Scope::default().for_enemies(),
        "^nearby enemy monsters' " => Scope::default().for_enemies(),
        "against you" => Scope::default().for_enemies().on_enemy_actor(),
        "^hits against you " => Scope::default().for_enemies().flags(ModFlags::HIT),
        "^hits against you [hd][ae][va][el] " =>
            Scope::default().for_enemies().flags(ModFlags::HIT),
        "^enemies near your totems deal " => Scope::default().for_enemies(),
        "^enemies affected by your hazards recently [hgd][ae][via][enl] " =>
            Scope::default().for_enemies().tag(own_condition("AffectedByHazardRecently")),
        "^your flasks grant " => Scope::default(),
        "^when hit, " => Scope::default(),
        "^you and allies [hgd][ae][via][enl] " => Scope::default(),
        "^auras from your skills grant " => Scope::default().for_own_auras(),
        "^auras grant " => Scope::default().for_own_auras(),
        "^banners also grant " => Scope::default().for_own_auras().for_own_banners(),
        "^you and nearby allies " => Scope::default().for_aura(),
        "^you and nearby allies [hgd][ae][via][enl] " => Scope::default().for_aura(),
        "^nearby allies [hgd][ae][via][enl] " => Scope::default().for_aura().only_allies(),
        "allies in your presence " => Scope::default().for_aura().only_allies(),
        "allies in your presence [hgd][ae][via][enl] " => Scope::default().for_aura().only_allies(),
        "^you and allies in your presence [hgd][ae][via][enl] " => Scope::default().for_aura(),
        "^every rage also grants " => Scope::default().tag(multiplier("RageEffect")),
        "^each rage also grants " => Scope::default().tag(multiplier("RageEffect")),
        "^every (%d+) rage also grants " =>
            Scope::default().tag(multiplier("RageEffect").div(c.num(1))),
        "^you and allies affected by auras from your skills [hgd][ae][via][enl] " =>
            Scope::default().tag(condition("AffectedByAura")),
        "^take " => Scope::default().suffix("Taken"),
        "^marauder: " => Scope::default().tag(condition("ConnectedToMarauderStart")),
        "^duelist: " => Scope::default().tag(condition("ConnectedToDuelistStart")),
        "^ranger: " => Scope::default().tag(condition("ConnectedToRangerStart")),
        "^shadow: " => Scope::default().tag(condition("ConnectedToShadowStart")),
        "^witch: " => Scope::default().tag(condition("ConnectedToWitchStart")),
        "^templar: " => Scope::default().tag(condition("ConnectedToTemplarStart")),
        "^scion: " => Scope::default().tag(condition("ConnectedToScionStart")),
        "^skills supported by spellslinger have " =>
            Scope::default().tag(condition("SupportedBySpellslinger")),
        "^skills that have dealt a critical hit in the past 8 seconds deal " =>
            Scope::default().tag(condition("CritInPast8Sec")),
        "^skills used while readied [hd][ae][va][el] " =>
            Scope::default().tag(condition("Readied")),
        "^skills used while readied gain " => Scope::default().tag(condition("Readied")),
        "^opening blows [hd][ae][va][el] " => Scope::default()
            .keywords(KeywordFlags::HIT)
            .tag(condition("OpeningBlow")),
        "^blink arrow and mirror arrow have " =>
            Scope::default().tag(ModTag::skill_name(&["Blink Arrow", "Mirror Arrow"])),
        "attacks with energy blades " =>
            Scope::default().flags(ModFlags::ATTACK).tag(condition("AffectedByEnergyBlade")),
        "^for each nearby corpse, " => Scope::default().tag(multiplier("NearbyCorpse")),
        "^enemies in your link beams have " =>
            Scope::default().tag(condition("BetweenYouAndLinkedTarget")).for_enemies(),
        "^consecrated ground you create also grants " =>
            Scope::default().tag(condition("OnConsecratedGround")),
        "^while a unique enemy is in your presence, " =>
            Scope::default().tag(enemy_condition("RareOrUnique")),
        "^while a pinnacle atlas boss is in your presence, " =>
            Scope::default().tag(enemy_condition("PinnacleBoss")),
        "^enemies in your presence " =>
            Scope::default().for_enemies().tag(enemy_condition("EnemyInPresence")),
        "^enemies in your presence [hgd][ae][via][enl] " =>
            Scope::default().for_enemies().tag(enemy_condition("EnemyInPresence")),
        "^body armour grants " =>
            Scope::default().tag(item_condition("Body Armour").rarity("NORMAL")),
    }
}
