-- Encodes the Legion (timeless jewel) passive tables as JSON fragments for the game data bundle.
-- Returns a function `(src, codec, array) -> legion_json, index_json`. The node index is `nil`
-- when the game has no lookup tables (PoE 2).

local function encode_stat(key, stat, codec)
	return string.format(
		'{"key":%s,"index":%s,"min":%s,"max":%s,"fmt":%s}',
		codec.str(key),
		codec.num(stat.index),
		codec.num(stat.min),
		codec.num(stat.max),
		codec.str(stat.fmt or "d")
	)
end

local function string_array(list, codec)
	local parts = {}
	for i, item in ipairs(list or {}) do
		parts[i] = codec.str(item)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

local function encode_legion_node(node, codec)
	local keys = {}
	for key in pairs(node.stats or {}) do
		keys[#keys + 1] = key
	end
	table.sort(keys)
	local stats = {}
	for i, key in ipairs(keys) do
		stats[i] = encode_stat(key, node.stats[key], codec)
	end
	return string.format(
		'{"id":%s,"name":%s,"stat_lines":%s,"sorted_stats":%s,"stats":[%s]}',
		codec.str(node.id),
		codec.str(node.dn),
		string_array(node.sd, codec),
		string_array(node.sortedStats, codec),
		table.concat(stats, ",")
	)
end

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
		local map = mapping.localIdToGlobalId[jewel_type] or {}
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

-- Display names of the Abyss notables by stat id, or an empty object without the file.
local function encode_abyss_names(path, codec)
	local file = io.open(path, "r")
	if not file then
		return "{}"
	end
	file:close()
	local names = dofile(path)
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

return function(src, codec, array, with_index)
	local dir = src .. "/Data/TimelessJewelData/"
	local legion = dofile(dir .. "LegionPassives.lua")
	local encode = function(node)
		return encode_legion_node(node, codec)
	end
	local legion_json = string.format(
		'{"nodes":%s,"additions":%s,"abyss_notable_names":%s}',
		array(legion.nodes, encode),
		array(legion.additions, encode),
		encode_abyss_names(dir .. "AbyssNotableNames.lua", codec)
	)
	if not with_index then
		return legion_json, nil
	end
	return legion_json, encode_index(dofile(dir .. "NodeIndexMapping.lua"), codec)
end
