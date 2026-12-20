-- Exports a normalized `GameDataBundle` JSON file (base items, gems, granted effects) from an
-- upstream PoB `Data/Bases/*.lua`, `Data/Gems.lua`, and `Data/Skills/*.lua`.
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

local function skill_type_name(value)
	return assert(codec.skill_type_names[value], "unknown skill type " .. tostring(value))
end

local function opt(val, fmt)
	return val == nil and "null" or fmt(val)
end

local function array(items, fmt)
	local parts = {}
	for i, item in ipairs(items) do
		parts[i] = fmt(item)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

-- `fields` is an ordered list of `{ key, encoded_value }` pairs.
local function obj(fields)
	local parts = {}
	for _, field in ipairs(fields) do
		-- A `nil` encoded value omits the field.
		if field[2] ~= nil then
			parts[#parts + 1] = str(field[1]) .. ":" .. field[2]
		end
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local function sorted_keys(tbl, keep)
	local keys = {}
	for key, value in pairs(tbl or {}) do
		if keep(key, value) then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	return keys
end

local function is_numeric_key(key)
	return type(key) == "number"
end

local function is_string_key(key)
	return type(key) == "string"
end

local function true_keys(tbl)
	return sorted_keys(tbl, function(_, value)
		return value == true
	end)
end

local function string_list(val)
	if val == nil then
		return {}
	elseif type(val) == "string" then
		return { val }
	end
	return val
end

local function number_map(tbl)
	local fields = {}
	for _, key in ipairs(sorted_keys(tbl, is_string_key)) do
		fields[#fields + 1] = { key, num(tbl[key]) }
	end
	return obj(fields)
end

local function string_map(tbl)
	local fields = {}
	for _, key in ipairs(sorted_keys(tbl, is_string_key)) do
		fields[#fields + 1] = { key, str(tbl[key]) }
	end
	return obj(fields)
end

local function list_dir(dir)
	local names = {}
	local pipe = assert(io.popen('ls "' .. dir .. '"'))
	for name in pipe:lines() do
		local base = name:match("^(.+)%.lua$")
		if base then
			names[#names + 1] = base
		end
	end
	pipe:close()
	table.sort(names)
	return names
end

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

-- Gems -------------------------------------------------------------------------------------

-- Mirrors `Data.lua`: `additionalGrantedEffectId1..n` until the first gap. Upstream adds the Barbs
-- trigger effect at load time, so the raw gem table lacks it.
local function additional_granted_effect_ids(gem)
	local ids = {}
	while gem["additionalGrantedEffectId" .. (#ids + 1)] do
		ids[#ids + 1] = gem["additionalGrantedEffectId" .. (#ids + 1)]
	end
	if gem.name:sub(1, 7) == "Barbs I" then
		local suffix = ({ ["Barbs II"] = "Two", ["Barbs III"] = "Three" })[gem.name] or ""
		ids[#ids + 1] = "TriggeredBarbsPlayer" .. suffix
	end
	return ids
end

local function skill_origin(skill)
	return skill.fromItem and "item" or skill.fromTree and "passive" or "gem"
end

-- Which gem lists of upstream offer a gem (`GemSelectControl.lua`, `PopulateGemList`).
local function gem_listing(skill)
	local from_source = game == "poe2" and skill_origin(skill) ~= "gem"
	if skill.hideFromGemList or from_source or (skill.imbuedOnly and skill.legacy) then
		return "hidden"
	end
	return skill.imbuedOnly and "imbued" or skill.legacy and "legacy" or "listed"
end

local function encode_gem(id, gem, skill)
	return obj({
		{ "id", str(id) },
		{ "name", str(gem.name) },
		{ "game_id", str(gem.gameId) },
		{ "granted_effect_id", str(gem.grantedEffectId) },
		{ "secondary_granted_effect_id", opt(gem.secondaryGrantedEffectId, str) },
		{ "additional_granted_effect_ids", array(additional_granted_effect_ids(gem), str) },
		{ "granted_effect_display_order", array(gem.grantedEffectDisplayOrder or {}, num) },
		{ "tags", array(true_keys(gem.tags), str) },
		{ "gem_family", opt(gem.gemFamily, str) },
		{ "tag_string", str(gem.tagString or "") },
		{ "gem_type", opt(gem.gemType, str) },
		{ "tier", opt(gem.Tier, num) },
		{ "weapon_requirements", opt(gem.weaponRequirements, str) },
		{ "secondary_effect_name", opt(gem.secondaryEffectName, str) },
		{ "req_str", num(gem.reqStr or 0) },
		{ "req_dex", num(gem.reqDex or 0) },
		{ "req_int", num(gem.reqInt or 0) },
		{ "natural_max_level", num(gem.naturalMaxLevel or 1) },
		{ "is_support", (gem.tags or {}).support == true and "true" or "false" },
		{ "is_lineage", skill.isLineage and "true" or "false" },
		{ "listing", str(gem_listing(skill)) },
	})
end

-- Mirrors `Data.lua`: a Vaal gem also exists with each transfigured version of its base skill.
local function add_transfigured_vaal_gems(gems, skills)
	local added = {}
	for id, gem in pairs(gems) do
		for _, alt in ipairs({ "AltX", "AltY" }) do
			local skill = gem.vaalGem and skills[gem.secondaryGrantedEffectId .. alt]
			if skill then
				local variant = copyTable(gem)
				variant.name = "Vaal " .. skill.baseTypeName
				variant.secondaryGrantedEffectId = gem.secondaryGrantedEffectId .. alt
				added[id .. alt] = variant
			end
		end
	end
	for id, gem in pairs(added) do
		gems[id] = gem
	end
end

-- Granted effects --------------------------------------------------------------------------

local function level_numbers(levels)
	return sorted_keys(levels, is_numeric_key)
end

local function encode_skill_level(level, row)
	return obj({
		{ "level", num(level) },
		{ "level_requirement", num(row.levelRequirement or 0) },
		{ "crit_chance", opt(row.critChance, num) },
		{ "damage_effectiveness", opt(row.damageEffectiveness, num) },
		{ "base_multiplier", opt(row.baseMultiplier, num) },
		{ "attack_speed_multiplier", opt(row.attackSpeedMultiplier, num) },
		{ "additional_attack_time", opt(row.additionalAttackTime, num) },
		{ "pvp_damage_multiplier", opt(row.PvPDamageMultiplier, num) },
		{ "attack_time", row.attackTime ~= nil and num(row.attackTime) or nil },
		{ "cooldown", opt(row.cooldown, num) },
		{ "stored_uses", opt(row.storedUses, num) },
		{ "vaal_stored_uses", opt(row.vaalStoredUses, num) },
		{ "soul_prevention_duration", opt(row.soulPreventionDuration, num) },
		{ "mana_multiplier", opt(row.manaMultiplier, num) },
		{ "stat_interpolation", array(row.statInterpolation or {}, num) },
		{ "cost", number_map(row.cost) },
		{
			"reservation",
			number_map({
				manaReservationFlat = row.manaReservationFlat,
				manaReservationPercent = row.manaReservationPercent,
				lifeReservationPercent = row.lifeReservationPercent,
				spiritReservationFlat = row.spiritReservationFlat,
				reservationMultiplier = row.reservationMultiplier,
			}),
		},
	})
end

-- Upstream `calcLib.buildSkillInstanceStats` reads `level[index] or 1` for each stat key. Read
-- every index up to the key count, so a gap in the row cannot truncate later values.
local padded_rows, truncated_rows = 0, 0

local function stat_level_values(row, stat_count)
	local values = {}
	for i = 1, stat_count do
		values[i] = row[i] or 1
	end
	local extra = 0
	for _ in ipairs(row) do
		extra = extra + 1
	end
	padded_rows = padded_rows + (extra < stat_count and 1 or 0)
	truncated_rows = truncated_rows + (extra > stat_count and 1 or 0)
	return values
end

local function encode_stat_level(level, row, stat_count)
	local values = stat_level_values(row, stat_count)
	return obj({
		{ "level", num(level) },
		{ "actor_level", opt(row.actorLevel, num) },
		{ "crit_chance", opt(row.critChance, num) },
		{ "base_multiplier", opt(row.baseMultiplier, num) },
		{ "stat_interpolation", array(row.statInterpolation or {}, num) },
		{ "values", array(values, num) },
	})
end

local function encode_levels(levels, encode_row, ...)
	local parts = {}
	for i, level in ipairs(level_numbers(levels)) do
		parts[i] = encode_row(level, levels[level], ...)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

local function encode_constant_stat(entry)
	return obj({ { "key", str(entry[1]) }, { "value", num(entry[2]) } })
end

-- Skill-local `statMap` entries extend or override the global `SkillStatMap.lua`.
local stat_map_skills, stat_map_stats = 0, 0

local function stat_map_json(map)
	local json, count = codec.encode_stat_map(map or {})
	stat_map_skills = stat_map_skills + (count > 0 and 1 or 0)
	stat_map_stats = stat_map_stats + count
	return json
end

-- Upstream `baseMods` are fixed mods that `CalcActiveSkill` adds to the skill. They live on the
-- granted effect in PoE 1 and on each stat set in PoE 2.
local base_mod_skills, base_mod_total = 0, 0

local function base_mods_json(holder)
	local json, count = codec.encode_mod_list(holder.baseMods)
	base_mod_skills = base_mod_skills + (count > 0 and 1 or 0)
	base_mod_total = base_mod_total + count
	return json
end

-- The stat description scope of a skill. PoE 2 strips a lowercase directory prefix from the name
-- (`StatDescriber.lua`, `getScope`). `pob-data-gen merge-extracted-tables` extracts the scopes
-- from the game files.
local function stat_description_scope(name)
	if game ~= "poe2" then
		return name
	end
	return (name:gsub("^specific_skill_stat_descriptions/", ""))
end

-- `holder` is a PoE 2 stat set or, for PoE 1, the granted effect itself.
local function encode_stat_set(holder, skill)
	local flags = holder.baseFlags or skill.baseFlags
	return obj({
		{ "label", opt(holder.label, str) },
		{
			"stat_description_scope",
			opt(holder.statDescriptionScope, function(name)
				return str(stat_description_scope(name))
			end),
		},
		{ "base_effectiveness", opt(holder.baseEffectiveness or skill.baseEffectiveness, num) },
		{
			"incremental_effectiveness",
			opt(holder.incrementalEffectiveness or skill.incrementalEffectiveness, num),
		},
		{
			"damage_incremental_effectiveness",
			opt(holder.damageIncrementalEffectiveness or skill.damageIncrementalEffectiveness, num),
		},
		{ "base_flags", array(true_keys(flags), str) },
		{ "cannot_hit", flags and flags.hit == false and "true" or nil },
		{ "stat_keys", array(holder.stats or {}, str) },
		{ "constant_stats", array(holder.constantStats or {}, encode_constant_stat) },
		{ "levels", encode_levels(holder.levels or {}, encode_stat_level, #(holder.stats or {})) },
		{ "stat_map", stat_map_json(holder.statMap) },
		-- PoE 1 keeps `baseMods` on the skill, where `encode_skill` exports them.
		{ "base_mods", holder ~= skill and base_mods_json(holder) or nil },
	})
end

local function encode_stat_sets(skill)
	if skill.statSets == nil then
		-- PoE 2 skills without `statSets` have none (upstream `Data.lua` sets `statSets = {}`).
		if game == "poe2" then
			return "[]"
		end
		return "[" .. encode_stat_set(skill, skill) .. "]"
	end
	local parts = {}
	for i, set in ipairs(skill.statSets) do
		parts[i] = encode_stat_set(set, skill)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

local function first_stat_set_value(skill, key)
	local first = skill.statSets and skill.statSets[1]
	return skill[key] or (first and first[key])
end

local function skill_type_set(set)
	local names = {}
	for value, enabled in pairs(set or {}) do
		if enabled == true then
			names[#names + 1] = skill_type_name(value)
		end
	end
	table.sort(names)
	return array(names, str)
end

-- Order matters: requirement lists use AND/OR/NOT operators between types.
local function skill_type_list(list)
	local names = {}
	for i, value in ipairs(list or {}) do
		names[i] = skill_type_name(value)
	end
	return array(names, str)
end

-- Both games list `{ stat, value_per_quality [, stat_set_indexes] }` on the granted effect.
local function encode_quality_stat(entry)
	return obj({
		{ "stat", str(entry[1]) },
		{ "per_quality", num(entry[2]) },
		{ "stat_set_indexes", array(entry[3] or {}, num) },
	})
end

-- A part sets or clears skill flags. Its other fields describe the part.
local function encode_skill_part(part)
	local flags = {}
	for _, key in ipairs(sorted_keys(part, function(_, value)
		return type(value) == "boolean"
	end)) do
		flags[#flags + 1] = { key, tostring(part[key]) }
	end
	return obj({ { "name", str(part.name) }, { "flags", obj(flags) } })
end

-- Upstream `color` of a granted effect.
local GEM_COLORS = { "red", "green", "blue", "white" }

local function encode_skill(id, skill)
	local first_level = (skill.levels or {})[level_numbers(skill.levels or {})[1]] or {}
	return obj({
		{ "id", str(id) },
		{ "name", str(skill.name) },
		{ "description", opt(skill.description, str) },
		{ "flavour_text", array(skill.flavourText or {}, str) },
		{ "legacy", tostring(skill.legacy == true) },
		{ "hidden", tostring(skill.hidden == true) },
		{ "is_support", skill.support == true and "true" or "false" },
		{
			"color",
			opt(skill.color, function(color)
				return str(assert(GEM_COLORS[color], "unknown skill color " .. tostring(color)))
			end),
		},
		{ "cast_time", opt(skill.castTime, num) },
		{ "base_effectiveness", opt(first_stat_set_value(skill, "baseEffectiveness"), num) },
		{
			"incremental_effectiveness",
			opt(first_stat_set_value(skill, "incrementalEffectiveness"), num),
		},
		{
			"damage_effectiveness",
			opt(skill.damageEffectiveness or first_level.damageEffectiveness, num),
		},
		{ "skill_types", skill_type_set(skill.skillTypes) },
		{ "require_skill_types", skill_type_list(skill.requireSkillTypes) },
		{ "add_skill_types", skill_type_list(skill.addSkillTypes) },
		{ "exclude_skill_types", skill_type_list(skill.excludeSkillTypes) },
		{ "levels", encode_levels(skill.levels or {}, encode_skill_level) },
		{ "quality_stats", array(skill.qualityStats or {}, encode_quality_stat) },
		{ "alt_quality_stats", array(skill.altQualityStats or {}, encode_quality_stat) },
		{ "stat_sets", encode_stat_sets(skill) },
		{ "base_mods", base_mods_json(skill) },
		{ "plus_version_of", skill.plusVersionOf and str(skill.plusVersionOf) or nil },
		{ "add_flags", array(true_keys(skill.addFlags), str) },
		{ "weapon_types", array(true_keys(skill.weaponTypes), str) },
		{ "minion_skill_types", skill_type_set(skill.minionSkillTypes) },
		{ "ignore_minion_types", tostring(skill.ignoreMinionTypes == true) },
		{ "supported_skills", str(skill.supportGemsOnly and "gems" or "any") },
		{ "cannot_be_supported", tostring(skill.cannotBeSupported == true) },
		{ "parts", array(skill.parts or {}, encode_skill_part) },
		{ "side_bar", str(skill.hideFromSideBar and "hide" or "show") },
		{ "minion_list", skill.minionList and array(skill.minionList, str) or nil },
		{ "gem_families", array(skill.gemFamily or {}, str) },
		{ "minion_uses", array(true_keys(skill.minionUses or {}), str) },
		{ "minion_item_source", str(skill.minionHasItemSet and "item_set" or "player") },
		{ "add_minion_list", array(skill.addMinionList or {}, str) },
		{ "supported_actor", str(skill.isTrigger and "player" or "any") },
		{ "origin", str(skill_origin(skill)) },
	})
end

local function load_skills()
	local skills = {}
	local dir = src .. "/Data/Skills"
	for _, file in ipairs(list_dir(dir)) do
		-- PoE 2 keeps non-skill asset tables next to the skill files.
		if file ~= "SkillAssets" then
			dofile(dir .. "/" .. file .. ".lua")(skills, codec.make_mod, codec.make_flag, codec.make_skill_data)
		end
	end
	return skills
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
local gems = dofile(src .. "/Data/Gems.lua")
local skills = load_skills()
add_transfigured_vaal_gems(gems, skills)
-- Mirrors `Data.lua`: the command skill of a gem shows as "Command" (an upstream temporary fix).
for _, gem in pairs(gems) do
	for _, id in ipairs(additional_granted_effect_ids(gem)) do
		if skills[id] and skills[id].name == "Command: {0} " then
			skills[id].name = "Command"
		end
	end
end
local minions = load_minions()

local file = assert(io.open(out_path, "w"))
file:write(string.format('{"game":%s,"upstream_commit":%s,\n', str(game), str(upstream_commit)))
local base_count = write_section(file, "bases", bases, encode_base)
file:write(",\n")
local gem_count = write_section(file, "gems", gems, function(id, gem)
	return encode_gem(id, gem, assert(skills[gem.grantedEffectId], id))
end)
file:write(",\n")
local skill_count = write_section(file, "skills", skills, encode_skill)
file:write(",\n")
local minion_count = write_map_section(file, "minions", minions, encode_minion)
local load_mods = dofile(script_dir .. "/load_mod_tables.lua")(src, os.getenv("MODS_IN"))
local affixes_json, clusters_json, affix_count, cluster_count, scalability_json =
	dofile(script_dir .. "/export_item_mods.lua")(
		game, src, codec, array, dofile(script_dir .. "/export_craft_sources.lua"), load_mods
	)
file:write(',\n"item_affixes":', affixes_json)
file:write(',\n"mod_scalability":', scalability_json)
if game == "poe2" then
	local renamed_bases = dofile(src .. "/Data/RenamedBases_1_0.lua")
	file:write(',\n"renamed_bases":', string_map(renamed_bases))
	local melee_skills, display_skills =
		dofile(script_dir .. "/export_character_melee_skills.lua")(src, codec, array, gems)
	file:write(',\n"character_melee_skills":', melee_skills)
	file:write(',\n"character_skill_display_mods":', display_skills)
	file:write(',\n"planner_mod_order":', dofile(script_dir .. "/export_planner_mod_order.lua")(load_mods, codec))
	file:write(',\n"jewel_radii":', dofile(script_dir .. "/export_jewel_radii.lua")(src, codec, array))
end
if clusters_json then
	file:write(',\n"cluster_jewels":', clusters_json)
end
if game == "poe1" then
	file:write(',\n"crucible":', dofile(script_dir .. "/export_crucible.lua")(src, codec, array))
	file:write(',\n"enchantments":', dofile(script_dir .. "/export_enchantments.lua")(src, codec, array))
	file:write(',\n"vestigial_mods":', dofile(script_dir .. "/export_vestigial.lua")(src, codec, array, load_mods))
	file:write(',\n"unique_valid_bases":', dofile(script_dir .. "/export_unique_bases.lua")(src, codec, array, bases, load_mods))
	file:write(',\n"tattoos":', dofile(script_dir .. "/export_tattoos.lua")(src, codec, array))
end
-- Both games have Legion passives. Only PoE 1 has the lookup tables and their node index.
local legion_json, index_json = dofile(script_dir .. "/export_timeless.lua")(src, codec, array, game == "poe1")
file:write(',\n"legion":', legion_json)
if index_json then
	file:write(',\n"timeless_index":', index_json)
end
file:write(',\n"flavour_text":', dofile(script_dir .. "/export_flavour_text.lua")(src, codec, array))
-- `Data/Costs.lua`: the resources of skill costs, in the order that gem tooltips list them.
file:write(',\n"costs":', array(dofile(src .. "/Data/Costs.lua"), function(cost)
	return obj({
		{ "resource", str(cost.Resource) },
		{ "text", str(cost.ResourceString) },
		{ "divisor", num(cost.Divisor) },
	})
end))
file:write(',\n"boss_skills":', dofile(script_dir .. "/export_boss_skills.lua")(src, codec))
file:write(',\n"config_options":', dofile(script_dir .. "/export_config_options.lua")(codec, game, script_dir))
file:write("\n}\n")
file:close()

io.stderr:write(string.format(
	"bases=%d gems=%d skills=%d minions=%d affixes=%d cluster_jewels=%d stat_sets_with_stat_map=%d stat_map_entries=%d "
		.. "skills_with_base_mods=%d base_mods=%d level_rows_padded=%d level_rows_truncated=%d typeless_mods_skipped=%d\n",
	base_count,
	gem_count,
	skill_count,
	minion_count,
	affix_count,
	cluster_count,
	stat_map_skills,
	stat_map_stats,
	base_mod_skills,
	base_mod_total,
	padded_rows,
	truncated_rows,
	codec.invalid_count
))
