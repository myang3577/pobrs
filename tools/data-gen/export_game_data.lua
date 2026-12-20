-- Exports a normalized `GameDataBundle` JSON file (base items, gems, granted effects) from an
-- upstream PoB `Data/Bases/*.lua`, and the gems and granted effects of `export_skills.lua`.
-- Run inside the pobrs-lua-parity Docker image (see export_game_data.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src GAME_DATA_OUT=/out/game-data-poe1.json \
--     luajit /tools/export_game_data.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("GAME_DATA_OUT"), "GAME_DATA_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

-- Global.lua defines the numeric `SkillType`, `ModFlag`, and `KeywordFlag` tables that skill data
-- needs. It only calls `copyTable` at load time.
function copyTable(tbl)
	local copy = {}
	for key, value in pairs(tbl) do
		copy[key] = value
	end
	return copy
end
dofile(src .. "/Data/Global.lua")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str, num = codec.str, codec.num
codec.skill_type_names = codec.build_skill_type_names(SkillType)

local json = dofile(script_dir .. "/json_fields.lua")(codec)
local opt, array, obj, sorted_keys = json.opt, json.array, json.obj, json.sorted_keys
local is_string_key, true_keys, string_list = json.is_string_key, json.true_keys, json.string_list
local string_map, list_dir = json.string_map, json.list_dir

-- Base items -------------------------------------------------------------------------------

local function encode_weapon(w)
	return obj({
		{ "phys_min", num(w.PhysicalMin or 0) },
		{ "phys_max", num(w.PhysicalMax or 0) },
		{ "fire_min", num(w.FireMin or 0) },
		{ "fire_max", num(w.FireMax or 0) },
		{ "cold_min", num(w.ColdMin or 0) },
		{ "cold_max", num(w.ColdMax or 0) },
		{ "lightning_min", num(w.LightningMin or 0) },
		{ "lightning_max", num(w.LightningMax or 0) },
		{ "chaos_min", num(w.ChaosMin or 0) },
		{ "chaos_max", num(w.ChaosMax or 0) },
		{ "crit_chance_base", num(w.CritChanceBase or 0) },
		{ "attack_rate_base", num(w.AttackRateBase or 0) },
		{ "range", num(w.Range or 0) },
		{ "reload_time_base", opt(w.ReloadTimeBase, num) },
	})
end

-- PoE 1 stores `<Stat>BaseMin`/`<Stat>BaseMax`. PoE 2 stores one fixed value per stat.
local function armor_range(a, poe1_name, poe2_name)
	local fixed = a[poe2_name] or 0
	return num(a[poe1_name .. "BaseMin"] or fixed), num(a[poe1_name .. "BaseMax"] or fixed)
end

local function encode_armor(a)
	local armor_min, armor_max = armor_range(a, "Armour", "Armour")
	local evasion_min, evasion_max = armor_range(a, "Evasion", "Evasion")
	local es_min, es_max = armor_range(a, "EnergyShield", "EnergyShield")
	local ward_min, ward_max = armor_range(a, "Ward", "Ward")
	return obj({
		{ "armour_min", armor_min },
		{ "armour_max", armor_max },
		{ "evasion_min", evasion_min },
		{ "evasion_max", evasion_max },
		{ "energy_shield_min", es_min },
		{ "energy_shield_max", es_max },
		{ "ward_min", ward_min },
		{ "ward_max", ward_max },
		{ "block_chance", num(a.BlockChance or 0) },
		{ "movement_penalty", num(a.MovementPenalty or 0) },
	})
end

local function encode_flask(f)
	return obj({
		{ "life", num(f.life or 0) },
		{ "mana", num(f.mana or 0) },
		{ "duration", num(f.duration or 0) },
		{ "charges_used", num(f.chargesUsed or 0) },
		{ "charges_max", num(f.chargesMax or 0) },
		{ "buff", array(string_list(f.buff), str) },
	})
end

local function encode_tincture(t)
	return obj({
		{ "mana_burn", num(t.manaBurn or 0) },
		{ "cooldown", num(t.cooldown or 0) },
	})
end

local function nested_string_array(val)
	return array(val or {}, function(inner)
		return array(inner, str)
	end)
end

local function encode_base(key, base)
	local req = base.req or {}
	return obj({
		-- PoE 2 keys bases by id because names are not unique. PoE 1 keys them by name.
		{ "name", str(base.name or key) },
		{ "base_id", opt(base.name and key or base.baseId, str) },
		{ "item_type", str(base.type) },
		{ "sub_type", opt(base.subType, str) },
		{ "socket_limit", opt(base.socketLimit, num) },
		{ "tags", array(true_keys(base.tags), str) },
		{ "influence_tags", base.influenceTags and string_map(base.influenceTags) or nil },
		{ "implicit", opt(base.implicit, str) },
		{ "implicit_mod_types", nested_string_array(base.implicitModTypes) },
		{ "spirit", opt(base.spirit, num) },
		{ "charm_limit", opt(base.charmLimit, num) },
		{ "quality", opt(base.quality, num) },
		{ "req_level", num(req.level or 0) },
		{ "req_str", num(req.str or 0) },
		{ "req_dex", num(req.dex or 0) },
		{ "req_int", num(req.int or 0) },
		{ "hidden", base.hidden and "true" or "false" },
		-- Only the bases that have it write it.
		{ "granted_skills_have_no_reservation", base.grantedSkillsHaveNoReservation and "true" or "false" },
		{ "weapon", opt(base.weapon, encode_weapon) },
		{ "armour", opt(base.armour, encode_armor) },
		{ "flask", opt(base.flask, encode_flask) },
		{ "charm", opt(base.charm, encode_flask) },
		{ "tincture", opt(base.tincture, encode_tincture) },
		-- Only the bases that have flavour text write it.
		{ "flavour_text", base.flavourText and array(base.flavourText, str) or nil },
	})
end

local function load_bases()
	local bases = {}
	local dir = src .. "/Data/Bases"
	for _, file in ipairs(list_dir(dir)) do
		dofile(dir .. "/" .. file .. ".lua")(bases)
	end
	return bases
end

-- Minions ----------------------------------------------------------------------------------

-- The tags of PoE 1 monsters that upstream rules read.
local MONSTER_TAGS = { beast = true, construct = true, skeleton = true, spider = true }

local function monster_tags(minion)
	local tags = {}
	for _, tag in ipairs(minion.monsterTags or {}) do
		if MONSTER_TAGS[tag] then
			tags[#tags + 1] = tag
		end
	end
	return tags
end

-- PoE 2 tames monsters as companions, which have their own resistances and reservation.
local function encode_companion(minion)
	return obj({
		{ "fire_resist", num(minion.companionFireResist) },
		{ "cold_resist", num(minion.companionColdResist) },
		{ "lightning_resist", num(minion.companionLightningResist) },
		{ "chaos_resist", num(minion.companionChaosResist) },
		{ "reservation", num(minion.companionReservation) },
	})
end

-- A monster that the player can raise as a specter or tame as a companion. The library of upstream
-- lists the monsters by category.
local function encode_monster(minion)
	local flags = minion.extraFlags or {}
	return obj({
		{ "category", str(minion.monsterCategory) },
		{ "spawn_locations", array(minion.spawnLocation or {}, str) },
		{ "recommended_spectre", tostring(flags.recommendedSpectre == true) },
		{ "recommended_beast", tostring(flags.recommendedBeast == true) },
		{ "itemised_corpse", tostring(minion.itemisedCorpse == true) },
	})
end

local function encode_minion(minion)
	local is_monster = minion.limit == "ActiveSpectreLimit" and minion.monsterCategory ~= nil
	local mod_list = codec.encode_mod_list(minion.modList)
	return obj({
		{ "name", str(minion.name) },
		{ "life", num(minion.life or 1) },
		{ "energy_shield", opt(minion.energyShield, num) },
		{ "armour", opt(minion.armour, num) },
		{ "evasion", opt(minion.evasion, num) },
		{ "fire_resist", num(minion.fireResist or 0) },
		{ "cold_resist", num(minion.coldResist or 0) },
		{ "lightning_resist", num(minion.lightningResist or 0) },
		{ "chaos_resist", num(minion.chaosResist or 0) },
		{ "damage", num(minion.damage or 1) },
		{ "damage_spread", num(minion.damageSpread or 0) },
		{ "attack_time", num(minion.attackTime or 1) },
		{ "attack_range", opt(minion.attackRange, num) },
		{ "base_movement_speed", opt(minion.baseMovementSpeed, num) },
		{ "weapon_type", opt(minion.weaponType1, str) },
		{ "base_damage_ignores_attack_speed", minion.baseDamageIgnoresAttackSpeed and "true" or "false" },
		{ "crit_chance", opt(minion.critChance, num) },
		{ "hostile", minion.hostile and "true" or "false" },
		{ "limit", opt(minion.limit, str) },
		{ "life_scaling", opt(minion.lifeScaling, str) },
		{ "damage_fixup", opt(minion.damageFixup, num) },
		{ "monster_tags", array(monster_tags(minion), str) },
		{ "spectre_reservation", opt(minion.spectreReservation, num) },
		{ "companion", minion.companionReservation and encode_companion(minion) or nil },
		{ "monster", is_monster and encode_monster(minion) or nil },
		{ "skill_list", array(minion.skillList or {}, str) },
		{ "mod_list", mod_list },
	})
end

-- Like upstream `Data.lua`, a specter is a minion with the specter limit, and it replaces a minion
-- with the same id.
local function load_minions()
	local minions = dofile(src .. "/Data/Minions.lua")(codec.make_mod, codec.make_flag)
	for id, specter in pairs(dofile(src .. "/Data/Spectres.lua")(codec.make_mod, codec.make_flag)) do
		specter.limit = "ActiveSpectreLimit"
		minions[id] = specter
	end
	return minions
end

-- Output -----------------------------------------------------------------------------------

-- Writes a JSON object keyed by id, for tables that the bundle stores as maps.
local function write_map_section(file, name, tbl, encode)
	local keys = sorted_keys(tbl, is_string_key)
	file:write('"', name, '":{')
	for i, key in ipairs(keys) do
		file:write(i > 1 and ",\n" or "\n", str(key), ":", encode(tbl[key]))
	end
	file:write("\n}")
	return #keys
end

local function write_section(file, name, tbl, encode)
	local keys = sorted_keys(tbl, is_string_key)
	file:write('"', name, '":[')
	for i, key in ipairs(keys) do
		file:write(i > 1 and ",\n" or "\n", encode(key, tbl[key]))
	end
	file:write("\n]")
	return #keys
end

local bases = load_bases()
-- `SKILL_DATA_DIR` has the gem and skill files that `pob-data-gen export-skills` wrote from the game
-- files. Without it, the export reads upstream's.
local skill_data_dir = os.getenv("SKILL_DATA_DIR")
if skill_data_dir == nil or skill_data_dir == "" then
	skill_data_dir = src .. "/Data"
end
local skill_data = dofile(script_dir .. "/export_skills.lua")(game, skill_data_dir, codec, json)
local gems = skill_data.gems
local minions = load_minions()

local file = assert(io.open(out_path, "w"))
file:write(string.format('{"game":%s,"upstream_commit":%s,\n', str(game), str(upstream_commit)))
local base_count = write_section(file, "bases", bases, encode_base)
file:write(",\n")
local gem_count = write_section(file, "gems", gems, skill_data.encode_gem)
file:write(",\n")
local skill_count = write_section(file, "skills", skill_data.skills, skill_data.encode_skill)
file:write(",\n")
local minion_count = write_map_section(file, "minions", minions, encode_minion)
local load_mods = dofile(script_dir .. "/load_mod_tables.lua")(src, os.getenv("MODS_IN"))
local load_data_file = dofile(script_dir .. "/load_data_file.lua")
local affixes_json, affix_count, scalability_json =
	dofile(script_dir .. "/export_item_mods.lua")(
		game, src, codec, array, dofile(script_dir .. "/export_craft_sources.lua"), load_mods, load_data_file
	)
file:write(',\n"item_affixes":', affixes_json)
file:write(',\n"mod_scalability":', scalability_json)
if game == "poe2" then
	local renamed_bases = dofile(src .. "/Data/RenamedBases_1_0.lua")
	file:write(',\n"renamed_bases":', string_map(renamed_bases))
	local melee_skills, display_skills =
		dofile(script_dir .. "/export_character_melee_skills.lua")(src, codec, array, gems, load_data_file)
	file:write(',\n"character_melee_skills":', melee_skills)
	file:write(',\n"character_skill_display_mods":', display_skills)
	file:write(',\n"planner_mod_order":', dofile(script_dir .. "/export_planner_mod_order.lua")(load_mods, codec))
	file:write(',\n"jewel_radii":', dofile(script_dir .. "/export_jewel_radii.lua")(src, codec, array, load_data_file))
end
if game == "poe1" then
	file:write(',\n"crucible":', dofile(script_dir .. "/export_crucible.lua")(src, codec, array))
	file:write(',\n"vestigial_mods":', dofile(script_dir .. "/export_vestigial.lua")(src, codec, array, load_mods))
	file:write(',\n"unique_valid_bases":', dofile(script_dir .. "/export_unique_bases.lua")(src, codec, array, bases, load_mods))
end
-- Both games have Legion passives. Only PoE 1 has the lookup tables and their node index.
local legion_json, index_json = dofile(script_dir .. "/export_timeless.lua")(src, codec, array, game == "poe1")
file:write(',\n"legion":', legion_json)
if index_json then
	file:write(',\n"timeless_index":', index_json)
end
file:write(',\n"boss_skills":', dofile(script_dir .. "/export_boss_skills.lua")(src, codec))
file:write(',\n"config_options":', dofile(script_dir .. "/export_config_options.lua")(codec, game, script_dir))
-- The staged bundle needs these keys for validation before build-uniques fills them in.
file:write(',\n"uniques":[],\n"rares":[]')
file:write("\n}\n")
file:close()

local counts = skill_data.counts()
io.stderr:write(string.format(
	"bases=%d gems=%d skills=%d minions=%d affixes=%d stat_sets_with_stat_map=%d stat_map_entries=%d "
		.. "skills_with_base_mods=%d base_mods=%d level_rows_padded=%d level_rows_truncated=%d typeless_mods_skipped=%d\n",
	base_count,
	gem_count,
	skill_count,
	minion_count,
	affix_count,
	counts.stat_map_skills,
	counts.stat_map_stats,
	counts.base_mod_skills,
	counts.base_mod_total,
	counts.padded_rows,
	counts.truncated_rows,
	codec.invalid_count
))
