-- Exports the PoE 1 Crucible modifiers and the title tags used by ItemClass:CanHaveMod.

local function unique_titles(data, key)
	local section = assert(data:match("data%." .. key .. " = (%b{})"), key)
	local names = {}
	for name in section:gmatch('%["([^"]+)"%] = true') do
		names[#names + 1] = name
	end
	assert(#names > 0, key)
	return names
end

return function(src, codec, array)
	local mods = dofile(src .. "/Data/Crucible.lua")
	local ids = {}
	for id in pairs(mods) do
		ids[#ids + 1] = id
	end
	table.sort(ids, function(a, b)
		local a_spawns = mods[a].type == "Spawn"
		local b_spawns = mods[b].type == "Spawn"
		if a_spawns ~= b_spawns then
			return a_spawns
		end
		return a < b
	end)
	local file = assert(io.open(src .. "/Modules/Data.lua"))
	local data = file:read("*a")
	file:close()
	local function titles(key)
		return array(unique_titles(data, key), codec.str)
	end
	return '{"mods":' .. array(ids, function(id)
		local mod = mods[id]
		local weights = {}
		for i, key in ipairs(mod.weightKey) do
			weights[i] = "[" .. codec.str(key) .. "," .. codec.num(mod.weightVal[i]) .. "]"
		end
		return '{"id":' .. codec.str(id)
			.. ',"tier":' .. codec.num(mod.tier)
			.. ',"locations":' .. array(mod.nodeLocation, codec.num)
			.. ',"lines":' .. array(mod, codec.str)
			.. ',"tags":' .. array(mod.modTags, codec.str)
			.. ',"weights":[' .. table.concat(weights, ",") .. ']}'
	end) .. ',"caster_uniques":' .. titles("casterTagCrucibleUniques")
		.. ',"minion_uniques":' .. titles("minionTagCrucibleUniques") .. "}"
end
