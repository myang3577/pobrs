-- Encodes PoE 1 Abyss notable display names (`AbyssNotableNames.lua`) and the timeless jewel
-- lookup table node index (`NodeIndexMapping.lua`). Legion substitute and addition passives come
-- from the local game files via `merge-extracted-tables`.
-- Returns a function `(src, codec) -> legion_json, index_json`.

local function sorted_numeric_keys(tbl)
	local keys = {}
	for key in pairs(tbl) do
		if type(key) == "number" then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	return keys
end

local function encode_index(mapping, codec)
	local nodes = {}
	for _, id in ipairs(sorted_numeric_keys(mapping)) do
		local entry = mapping[id]
		nodes[#nodes + 1] = string.format(
			'{"id":%s,"index":%s,"size":%s}',
			codec.num(id),
			codec.num(entry.index),
			codec.num(entry.size)
		)
	end
	local local_to_global = {}
	-- The Legion jewel types 1 to 6 and the Abyss jewel types 7 to 11 use local ids.
	for jewel_type = 1, 11 do
		local map = assert(mapping.localIdToGlobalId[jewel_type], "no local ids of jewel type " .. jewel_type)
		local pairs_json = {}
		for _, local_id in ipairs(sorted_numeric_keys(map)) do
			pairs_json[#pairs_json + 1] = string.format("[%s,%s]", codec.num(local_id), codec.num(map[local_id]))
		end
		local_to_global[jewel_type] = "[" .. table.concat(pairs_json, ",") .. "]"
	end
	return string.format(
		'{"size":%s,"size_notable":%s,"nodes":[%s],"local_to_global":[%s]}',
		codec.num(mapping.size),
		codec.num(mapping.sizeNotable),
		table.concat(nodes, ",\n"),
		table.concat(local_to_global, ",\n")
	)
end

-- Display names of the Abyss notables by stat id.
local function encode_abyss_names(names, codec)
	local keys = {}
	for key in pairs(names) do
		keys[#keys + 1] = key
	end
	table.sort(keys)
	local parts = {}
	for i, key in ipairs(keys) do
		parts[i] = codec.str(key) .. ":" .. codec.str(names[key])
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

return function(src, codec)
	local dir = src .. "/Data/TimelessJewelData/"
	local abyss_names = dofile(dir .. "AbyssNotableNames.lua")
	local legion_json = string.format('{"abyss_notable_names":%s}', encode_abyss_names(abyss_names, codec))
	return legion_json, encode_index(dofile(dir .. "NodeIndexMapping.lua"), codec)
end
