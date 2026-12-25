-- Encodes the upstream Gems.lua and Skills/*.lua tables for export_upstream_skills.lua.

return function(game, data_dir, codec, json)
	local str, num = codec.str, codec.num
	local opt, array, obj = json.opt, json.array, json.obj
	local sorted_keys, is_numeric_key, is_string_key = json.sorted_keys, json.is_numeric_key, json.is_string_key
	local true_keys, number_map, list_dir = json.true_keys, json.number_map, json.list_dir

	local function skill_type_name(value)
		return assert(codec.skill_type_names[value], "unknown skill type " .. tostring(value))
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
			{ "info_message", holder ~= skill and holder.infoMessage and str(holder.infoMessage) or nil },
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

	-- A part without a name only shows the stage input. The engine derives it from the stage limit.
	local function named_parts(skill)
		local parts = {}
		for _, part in ipairs(skill.parts or {}) do
			if part.name then
				parts[#parts + 1] = part
			end
		end
		return parts
	end

	-- Upstream `color` of a granted effect.
	local GEM_COLORS = { "red", "green", "blue", "white" }

	local function encode_skill(id, skill)
		local first_level = (skill.levels or {})[level_numbers(skill.levels or {})[1]] or {}
		return obj({
			{ "id", str(id) },
			{ "name", str(skill.name) },
			{ "skill_totem_id", game == "poe2" and skill.skillTotemId and num(skill.skillTotemId) or nil },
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
			{ "parts", array(named_parts(skill), encode_skill_part) },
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
		local dir = data_dir .. "/Skills"
		for _, file in ipairs(list_dir(dir)) do
			-- PoE 2 keeps non-skill asset tables next to the skill files.
			if file ~= "SkillAssets" then
				dofile(dir .. "/" .. file .. ".lua")(skills, codec.make_mod, codec.make_flag, codec.make_skill_data)
			end
		end
		return skills
	end

	local gems = dofile(data_dir .. "/Gems.lua")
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

	return {
		gems = gems,
		skills = skills,
		encode_gem = function(id, gem)
			return encode_gem(id, gem, assert(skills[gem.grantedEffectId], id))
		end,
		encode_skill = encode_skill,
		counts = function()
			return {
				stat_map_skills = stat_map_skills,
				stat_map_stats = stat_map_stats,
				base_mod_skills = base_mod_skills,
				base_mod_total = base_mod_total,
				padded_rows = padded_rows,
				truncated_rows = truncated_rows,
			}
		end,
	}
end
