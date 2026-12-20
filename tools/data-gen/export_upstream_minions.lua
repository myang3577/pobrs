-- Exports upstream `Data/Minions.lua` + `Data/Spectres.lua` in the `minions` bundle format for
-- `tools/data-gen/check_data_parity.sh`.

local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("MINIONS_OUT"), "MINIONS_OUT must be set")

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
local opt, array, obj, sorted_keys, is_string_key =
	json.opt, json.array, json.obj, json.sorted_keys, json.is_string_key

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

local function encode_companion(minion)
	return obj({
		{ "fire_resist", num(minion.companionFireResist) },
		{ "cold_resist", num(minion.companionColdResist) },
		{ "lightning_resist", num(minion.companionLightningResist) },
		{ "chaos_resist", num(minion.companionChaosResist) },
		{ "reservation", num(minion.companionReservation) },
	})
end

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

local minions = dofile(src .. "/Data/Minions.lua")(codec.make_mod, codec.make_flag)
for id, specter in pairs(dofile(src .. "/Data/Spectres.lua")(codec.make_mod, codec.make_flag)) do
	specter.limit = "ActiveSpectreLimit"
	minions[id] = specter
end

local keys = sorted_keys(minions, is_string_key)
local file = assert(io.open(out_path, "w"))
file:write("{")
for i, key in ipairs(keys) do
	file:write(i > 1 and ",\n" or "\n", str(key), ":", encode_minion(minions[key]))
end
file:write("\n}\n")
file:close()
