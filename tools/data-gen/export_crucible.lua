-- Exports the hand-written PoE 1 Crucible unique title tags used by ItemClass:CanHaveMod.
-- Crucible node modifiers come from the local game files via `merge-extracted-tables`.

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
	local file = assert(io.open(src .. "/Modules/Data.lua"))
	local data = file:read("*a")
	file:close()
	local function titles(key)
		return array(unique_titles(data, key), codec.str)
	end
	return '{"caster_uniques":' .. titles("casterTagCrucibleUniques")
		.. ',"minion_uniques":' .. titles("minionTagCrucibleUniques") .. "}"
end
