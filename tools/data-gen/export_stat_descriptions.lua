-- Encodes the stat description scopes that skills use (`Data/StatDescriptions`) as a JSON fragment
-- for the game data bundle, for upstream `Modules/StatDescriber.lua`.
-- Returns a function `(game, src, codec, array, skills) -> stat_descriptions_json` and a function
-- `(game, name) -> scope_name` that normalizes the scope name of a skill.

-- PoE 2 reads a scope from `Specific_Skill_Stat_Descriptions` first, and strips a lowercase
-- directory prefix from the name (`StatDescriber.lua`, `getScope`).
local function scope_name(game, name)
	if game ~= "poe2" then
		return name
	end
	return (name:gsub("^specific_skill_stat_descriptions/", ""))
end

local function scope_path(game, src, name)
	if game == "poe2" then
		local path = src .. "/Data/StatDescriptions/Specific_Skill_Stat_Descriptions/" .. name .. ".lua"
		local file = io.open(path, "rb")
		if file then
			file:close()
			return path
		end
	end
	return src .. "/Data/StatDescriptions/" .. name .. ".lua"
end

-- A limit bound of `#` matches any value. `{ "!", value }` matches every value but `value`.
local function encode_limit(limit, num)
	if limit[1] == "!" then
		return '{"not":' .. num(limit[2]) .. "}"
	end
	local function bound(value)
		return value == "#" and "null" or num(value)
	end
	return "[" .. bound(limit[1]) .. "," .. bound(limit[2]) .. "]"
end

-- Value functions such as `negate`. A function with a text argument, such as `reminderstring`,
-- changes no value, so it is not exported.
local function encode_transforms(variant, codec, array)
	local transforms = {}
	for _, spec in ipairs(variant) do
		if type(spec.v) == "number" then
			transforms[#transforms + 1] = spec
		end
	end
	return array(transforms, function(spec)
		return '{"name":' .. codec.str(spec.k) .. ',"stat":' .. codec.num(spec.v - 1) .. "}"
	end)
end

local function encode_variant(variant, codec, array)
	return '{"limits":'
		.. array(variant.limit or {}, function(limit)
			return encode_limit(limit, codec.num)
		end)
		.. ',"text":'
		.. codec.str(variant.text)
		.. ',"transforms":'
		.. encode_transforms(variant, codec, array)
		.. ',"gem_quality":'
		.. tostring(variant.gem_quality == true)
		.. "}"
end

local function encode_description(description, codec, array)
	local variants = {}
	for i, variant in ipairs(description[1] or {}) do
		variants[i] = variant
	end
	return '{"stats":'
		.. array(description.stats, codec.str)
		.. ',"variants":'
		.. array(variants, function(variant)
			return encode_variant(variant, codec, array)
		end)
		.. "}"
end

-- The index of each stat is 0-based: the position in `descriptions`.
local function encode_scope(scope, codec, array)
	local stats = {}
	for key, value in pairs(scope) do
		if type(key) == "string" and type(value) == "number" then
			stats[#stats + 1] = key
		end
	end
	table.sort(stats)
	local index = {}
	for i, stat in ipairs(stats) do
		index[i] = codec.str(stat) .. ":" .. codec.num(scope[stat] - 1)
	end
	return '{"parent":'
		.. (scope.parent and codec.str(scope.parent) or "null")
		.. ',"descriptions":'
		.. array(scope, function(description)
			return encode_description(description, codec, array)
		end)
		.. ',"stat_index":{'
		.. table.concat(index, ",")
		.. "}}"
end

-- PoE 1 value names (`Data/StatDescriptionFormatters.lua`), and the support names of
-- `display_indexable_non_active_support` (`Data/PearlSupports.lua`, without " Support").
local function encode_value_names(game, src, codec, array)
	if game ~= "poe1" then
		return "{}"
	end
	local names = dofile(src .. "/Data/StatDescriptionFormatters.lua")
	local pearl = {}
	for i, gem in ipairs(dofile(src .. "/Data/PearlSupports.lua")) do
		pearl[i] = gem.baseItemName and gem.baseItemName:gsub(" Support", "") or ""
	end
	names.display_indexable_non_active_support = pearl
	local keys = {}
	for key in pairs(names) do
		keys[#keys + 1] = key
	end
	table.sort(keys)
	local parts = {}
	for i, key in ipairs(keys) do
		parts[i] = codec.str(key) .. ":" .. array(names[key], codec.str)
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local function skill_scopes(skills)
	local names = {}
	for _, skill in pairs(skills) do
		for _, holder in ipairs(skill.statSets or { skill }) do
			if holder.statDescriptionScope then
				names[holder.statDescriptionScope] = true
			end
		end
	end
	return names
end

local function export(game, src, codec, array, skills)
	local scopes = {}
	local function load(name)
		name = scope_name(game, name)
		if scopes[name] == nil then
			local scope = dofile(scope_path(game, src, name))
			scopes[name] = scope
			if scope.parent then
				scope.parent = scope_name(game, scope.parent)
				load(scope.parent)
			end
		end
	end
	for name in pairs(skill_scopes(skills)) do
		load(name)
	end
	local names = {}
	for name in pairs(scopes) do
		names[#names + 1] = name
	end
	table.sort(names)
	local parts = {}
	for i, name in ipairs(names) do
		parts[i] = codec.str(name) .. ":" .. encode_scope(scopes[name], codec, array)
	end
	return '{"scopes":{'
		.. table.concat(parts, ",\n")
		.. '},"value_names":'
		.. encode_value_names(game, src, codec, array)
		.. "}"
end

return export, scope_name
