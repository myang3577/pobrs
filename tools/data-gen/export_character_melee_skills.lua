-- Exports the PoE 2 default weapon attack table (`Data/CharacterMeleeSkills.lua`), resolving each
-- gem `gameId` to its `grantedEffectId` as upstream `Modules/Data.lua` does and dropping entries
-- whose gem is not in `Data/Gems.lua`.
-- Returns a function `(src, codec, array, gems) -> character_melee_skills_json`.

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

return function(src, codec, array, gems)
	local effect_by_game_id = {}
	for _, id in ipairs(sorted_string_keys(gems)) do
		local gem = gems[id]
		if gem.gameId and not effect_by_game_id[gem.gameId] then
			effect_by_game_id[gem.gameId] = gem.grantedEffectId
		end
	end

	local raw = dofile(src .. "/Data/CharacterMeleeSkills.lua")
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
			if #resolved > 0 then
				off_parts[#off_parts + 1] = codec.str(off_class) .. ":" .. array(resolved, codec.str)
			end
		end
		if #off_parts > 0 then
			main_parts[#main_parts + 1] = codec.str(main_class) .. ":{" .. table.concat(off_parts, ",") .. "}"
		end
	end
	assert(#main_parts > 0, "no resolved entries in Data/CharacterMeleeSkills.lua")
	return "{" .. table.concat(main_parts, ",") .. "}"
end
