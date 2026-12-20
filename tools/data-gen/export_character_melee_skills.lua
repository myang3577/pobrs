-- Exports the PoE 2 default weapon attack table (`Data/CharacterMeleeSkills.lua`), resolving each
-- gem `gameId` to its `grantedEffectId` as upstream `Modules/Data.lua` does and dropping entries
-- whose gem is not in `Data/Gems.lua`.
-- Also resolves implicit equipment grants from Data/CharacterSkillDisplayMods.lua.

local function sorted_string_keys(tbl)
	local keys = {}
	for key in pairs(tbl or {}) do
		if type(key) == "string" then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	return keys
end

return function(src, codec, array, gems, load_data_file)
	local effect_by_game_id = {}
	for _, id in ipairs(sorted_string_keys(gems)) do
		local gem = gems[id]
		if gem.gameId and not effect_by_game_id[gem.gameId] then
			effect_by_game_id[gem.gameId] = gem.grantedEffectId
		end
	end

	local raw = load_data_file(src, "character_melee_skills")
	local main_parts = {}
	for _, main_class in ipairs(sorted_string_keys(raw)) do
		local off_parts = {}
		local off_hands = raw[main_class]
		for _, off_class in ipairs(sorted_string_keys(off_hands)) do
			local resolved = {}
			for _, game_id in ipairs(off_hands[off_class]) do
				local effect_id = effect_by_game_id[game_id]
				if effect_id then
					resolved[#resolved + 1] = effect_id
				end
			end
			off_parts[#off_parts + 1] = codec.str(off_class) .. ":" .. array(resolved, codec.str)
		end
		main_parts[#main_parts + 1] = codec.str(main_class) .. ":{" .. table.concat(off_parts, ",") .. "}"
	end
	assert(#main_parts > 0, "no resolved entries in Data/CharacterMeleeSkills.lua")
	local display = load_data_file(src, "character_skill_display_mods")
	local display_parts = {}
	for _, item_type in ipairs(sorted_string_keys(display)) do
		local lines = {}
		for _, line in ipairs(sorted_string_keys(display[item_type])) do
			local grant = display[item_type][line]
			local skill_id = assert(effect_by_game_id[grant.gameId], "missing gem " .. grant.gameId)
			lines[#lines + 1] = codec.str(line:lower()) .. ':{"skill_id":' .. codec.str(skill_id)
				.. ',"off_hand_only":' .. tostring(grant.offHandOnly) .. '}'
		end
		display_parts[#display_parts + 1] = codec.str(item_type) .. ":{" .. table.concat(lines, ",") .. "}"
	end
	return "{" .. table.concat(main_parts, ",") .. "}", "{" .. table.concat(display_parts, ",") .. "}"
end
