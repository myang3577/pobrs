-- Exports a normalized `GameDataBundle` JSON file (base items, gems, granted effects) from an
-- upstream PoB `Data/Bases/*.lua` and the JSON that the Rust skill exporter wrote.
-- Run inside the pobrs-lua-parity Docker image (see export_game_data.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src GAME_DATA_OUT=/out/game-data-poe1.json \
--     luajit /tools/export_game_data.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("GAME_DATA_OUT"), "GAME_DATA_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

local skill_json_dir = assert(os.getenv("SKILL_JSON_DIR"), "SKILL_JSON_DIR must be set")

local function read_skill_section(name)
	local input = assert(io.open(skill_json_dir .. "/" .. name .. ".json"))
	local text = input:read("*a")
	input:close()
	return text
end

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str, num = codec.str, codec.num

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

-- Output -----------------------------------------------------------------------------------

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
local gem_json = read_skill_section("gems")

local file = assert(io.open(out_path, "w"))
file:write(string.format('{"game":%s,"upstream_commit":%s,\n', str(game), str(upstream_commit)))
local base_count = write_section(file, "bases", bases, encode_base)
file:write(',\n"gems":', gem_json)
file:write(',\n"skills":', read_skill_section("skills"))
local load_mods = dofile(script_dir .. "/load_mod_tables.lua")(src, os.getenv("MODS_IN"))
local load_data_file = dofile(script_dir .. "/load_data_file.lua")
local affixes_json, affix_count, scalability_json =
	dofile(script_dir .. "/export_item_mods.lua")(
		game, src, codec, array, dofile(script_dir .. "/export_craft_sources.lua"), load_mods, load_data_file
	)
file:write(',\n"item_affixes":', affixes_json)
file:write(',\n"mod_scalability":', scalability_json)
if game == "poe2" then
	-- The melee export needs only the gem-to-effect links.
	local gem_rows, _, err = require("dkjson").decode(gem_json)
	assert(gem_rows, err)
	local gems = {}
	for _, gem in ipairs(gem_rows) do
		gems[gem.id] = { gameId = gem.game_id, grantedEffectId = gem.granted_effect_id }
	end
	local melee_skills, display_skills =
		dofile(script_dir .. "/export_character_melee_skills.lua")(src, codec, array, gems, load_data_file)
	file:write(',\n"character_melee_skills":', melee_skills)
	file:write(',\n"character_skill_display_mods":', display_skills)
	file:write(',\n"planner_mod_order":', dofile(script_dir .. "/export_planner_mod_order.lua")(load_mods, codec))
end
-- Both games have Legion passives. Only PoE 1 has the lookup tables and their node index.
local legion_json, index_json = dofile(script_dir .. "/export_timeless.lua")(src, codec, array, game == "poe1")
file:write(',\n"legion":', legion_json)
if index_json then
	file:write(',\n"timeless_index":', index_json)
end
-- The staged bundle needs these keys for validation before build-uniques fills them in.
file:write(',\n"uniques":[],\n"rares":[]')
file:write("\n}\n")
file:close()

io.stderr:write(string.format("bases=%d affixes=%d\n", base_count, affix_count))
