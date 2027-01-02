-- Exports pinned upstream Lua tables for enchantments, cluster jewels, Crucible modifiers,
-- tattoos, and Legion passives into JSON reference files for `task data:parity`.
local game = assert(os.getenv("POB_GAME"), "set POB_GAME")
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_dir = assert(os.getenv("OUT_DIR"), "set OUT_DIR")
local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")

local function array(items, fmt)
	local parts = {}
	for i, item in ipairs(items) do
		parts[i] = fmt(item)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

local function write_file(name, text)
	local path = out_dir .. "/" .. game .. "-upstream-" .. name .. ".json"
	local file = assert(io.open(path, "w"))
	assert(file:write(text))
	assert(file:close())
end

local function sorted_keys(tbl)
	local keys = {}
	for key in pairs(tbl or {}) do
		if type(key) == "string" then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	return keys
end

-- The slots of the latest tree. The list of each older tree is the start of it.
local function latest_jewel_slots()
	dofile(src .. "/GameVersions.lua")
	return dofile(src .. "/TreeData/" .. latestTreeVersion .. "/tree.lua").jewelSlots
end

local function export_legion()
	local legion = dofile(src .. "/Data/TimelessJewelData/LegionPassives.lua")
	local function encode_stat(key, stat)
		return string.format(
			'{"key":%s,"index":%s,"min":%s,"max":%s,"fmt":%s}',
			codec.str(key),
			codec.num(stat.index),
			codec.num(stat.min),
			codec.num(stat.max),
			codec.str(stat.fmt or "d")
		)
	end
	local function encode_node(node)
		local keys = sorted_keys(node.stats)
		local stats = {}
		for i, key in ipairs(keys) do
			stats[i] = encode_stat(key, node.stats[key])
		end
		return string.format(
			'{"id":%s,"name":%s,"stat_lines":%s,"sorted_stats":%s,"stats":[%s]}',
			codec.str(node.id),
			codec.str(node.dn),
			array(node.sd or {}, codec.str),
			array(node.sortedStats or {}, codec.str),
			table.concat(stats, ",")
		)
	end
	local function encode_override(node)
		return string.format('{"hash":%s,"passive":%s}', codec.num(node.hash), encode_node(node))
	end
	local function encode_conquest()
		local inputs = {}
		for node_id, input in pairs(legion.overrideHashInputs) do
			inputs[#inputs + 1] = string.format(
				'"%d":{"stat_count":%s,"stat2":%s,"stat3":%s,"stat5":%s}',
				node_id,
				codec.num(input[1]),
				codec.num(input[2]),
				codec.num(input[3]),
				codec.num(input[4])
			)
		end
		-- Upstream keeps the pools only in its lookup tables.
		return string.format(
			'{"pools":{},"overrides":%s,"override_inputs":{%s},"jewel_slots":%s}',
			array(legion.overrides, encode_override),
			table.concat(inputs, ","),
			array(latest_jewel_slots(), codec.num)
		)
	end
	local conquest = game == "poe2" and ',"conquest":' .. encode_conquest() or ""
	write_file(
		"legion",
		string.format(
			'{"nodes":%s,"additions":%s%s}',
			array(legion.nodes, encode_node),
			array(legion.additions, encode_node),
			conquest
		)
	)
end

local function export_cluster_jewels()
	local CLUSTER_LIMITS = {
		Small = { max_notables = 1, max_sockets = 0 },
		Medium = { max_notables = 2, max_sockets = 1 },
		Large = { max_notables = 3, max_sockets = 2 },
	}
	local data = dofile(src .. "/Data/ClusterJewels.lua")
	local base_names = sorted_keys(data.jewels)
	table.sort(base_names, function(a, b)
		local sa = assert(data.jewels[a].sizeIndex, a .. " has no sizeIndex")
		local sb = assert(data.jewels[b].sizeIndex, b .. " has no sizeIndex")
		if sa ~= sb then
			return sa < sb
		end
		return a < b
	end)
	local encoded = {}
	for _, base_name in ipairs(base_names) do
		local jewel = data.jewels[base_name]
		local limits = assert(CLUSTER_LIMITS[jewel.size], "unknown cluster jewel size " .. jewel.size)
		local skills = {}
		for i, skill_id in ipairs(sorted_keys(jewel.skills)) do
			local skill = jewel.skills[skill_id]
			skills[i] = string.format(
				'{"id":%s,"name":%s,"tag":%s,"stats":%s,"enchant":%s}',
				codec.str(skill_id),
				codec.str(skill.name),
				codec.str(skill.tag),
				array(skill.stats, codec.str),
				array(skill.enchant, codec.str)
			)
		end
		encoded[#encoded + 1] = string.format(
			'{"base_name":%s,"size":%s,"min_nodes":%s,"max_nodes":%s,"max_notables":%s,"max_sockets":%s,'
				.. '"size_index":%s,"small_indices":%s,"notable_indices":%s,"socket_indices":%s,'
				.. '"total_indices":%s,"skills":[%s]}',
			codec.str(base_name),
			codec.str(jewel.size),
			codec.num(jewel.minNodes),
			codec.num(jewel.maxNodes),
			codec.num(limits.max_notables),
			codec.num(limits.max_sockets),
			codec.num(jewel.sizeIndex),
			array(jewel.smallIndicies, codec.num),
			array(jewel.notableIndicies, codec.num),
			array(jewel.socketIndicies, codec.num),
			codec.num(jewel.totalIndicies),
			table.concat(skills, ",")
		)
	end
	local sort_order = {}
	for _, name in ipairs(sorted_keys(data.notableSortOrder)) do
		sort_order[#sort_order + 1] = codec.str(name) .. ":" .. codec.num(data.notableSortOrder[name])
	end
	write_file(
		"cluster_jewels",
		string.format(
			'{"jewels":[%s],"special_skills":{"notable_sort_order":{%s},"keystones":%s}}',
			table.concat(encoded, ","),
			table.concat(sort_order, ","),
			array(data.keystones, codec.str)
		)
	)
end

local function export_crucible_mods()
	local mods = dofile(src .. "/Data/Crucible.lua")
	local ids = sorted_keys(mods)
	table.sort(ids, function(a, b)
		local a_spawns = mods[a].type == "Spawn"
		local b_spawns = mods[b].type == "Spawn"
		if a_spawns ~= b_spawns then
			return a_spawns
		end
		return a < b
	end)
	write_file("crucible", array(ids, function(id)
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
			.. ',"weights":[' .. table.concat(weights, ",") .. "]}"
	end))
end

local function export_enchantments()
	local WEAPON_TYPES = {
		"Bow", "Claw", "Dagger", "Staff", "Wand", "One Handed Axe", "One Handed Mace", "One Handed Sword",
		"Sceptre", "Thrusting One Handed Sword", "Fishing Rod", "Two Handed Axe", "Two Handed Mace",
		"Two Handed Sword",
	}
	local ENCHANTMENT_SOURCES = {
		{ id = "ENKINDLING", label = "Enkindling Orb" },
		{ id = "INSTILLING", label = "Instilling Orb" },
		{ id = "RUNESMITH", label = "Runecraft Bench" },
		{ id = "HEIST", label = "Heist" },
		{ id = "HARVEST", label = "Harvest" },
		{ id = "DEDICATION", label = "Dedication to the Goddess" },
		{ id = "ENDGAME", label = "Eternal Labyrinth" },
		{ id = "MERCILESS", label = "Merciless Labyrinth" },
		{ id = "CRUEL", label = "Cruel Labyrinth" },
		{ id = "NORMAL", label = "Normal Labyrinth" },
	}
	local TYPE_FILES = {
		{ item_type = "Belt", file = "EnchantmentBelt" },
		{ item_type = "Body Armour", file = "EnchantmentBody" },
		{ item_type = "Boots", file = "EnchantmentBoots" },
		{ item_type = "Flask", file = "EnchantmentFlask" },
		{ item_type = "Gloves", file = "EnchantmentGloves" },
	}
	local function encode_source_map(tbl)
		local parts = {}
		for _, source_id in ipairs(sorted_keys(tbl)) do
			parts[#parts + 1] = codec.str(source_id) .. ":" .. array(tbl[source_id], codec.str)
		end
		return "{" .. table.concat(parts, ",") .. "}"
	end
	local function weapon_enchantments(weapon_tbl, base_type)
		local by_source = {}
		for source_id, entries in pairs(weapon_tbl) do
			if type(entries[1]) == "string" then
				by_source[source_id] = entries
			elseif type(entries[1]) == "table" then
				local matched = {}
				for _, entry in ipairs(entries) do
					if entry.types and entry.types[base_type] then
						matched[#matched + 1] = table.concat(entry, "/")
					end
				end
				if #matched > 0 then
					by_source[source_id] = matched
				end
			end
		end
		return by_source
	end
	local sources_json = array(ENCHANTMENT_SOURCES, function(source)
		return '{"id":' .. codec.str(source.id) .. ',"label":' .. codec.str(source.label) .. "}"
	end)
	local helmet_tbl = dofile(src .. "/Data/EnchantmentHelmet.lua")
	local helmet_parts = {}
	for _, skill in ipairs(sorted_keys(helmet_tbl)) do
		helmet_parts[#helmet_parts + 1] = codec.str(skill) .. ":" .. encode_source_map(helmet_tbl[skill])
	end
	local by_type = {}
	for _, spec in ipairs(TYPE_FILES) do
		by_type[spec.item_type] = dofile(src .. "/Data/" .. spec.file .. ".lua")
	end
	local weapon_tbl = dofile(src .. "/Data/EnchantmentWeapon.lua")
	for _, base_type in ipairs(WEAPON_TYPES) do
		by_type[base_type] = weapon_enchantments(weapon_tbl, base_type)
	end
	local type_parts = {}
	for _, item_type in ipairs(sorted_keys(by_type)) do
		type_parts[#type_parts + 1] = codec.str(item_type) .. ":" .. encode_source_map(by_type[item_type])
	end
	write_file(
		"enchantments",
		'{"sources":' .. sources_json
			.. ',"helmet":{' .. table.concat(helmet_parts, ",") .. "}"
			.. ',"by_type":{' .. table.concat(type_parts, ",") .. "}}"
	)
end

local function export_tattoos()
	local tattoos = {}
	for _, tattoo in pairs(dofile(src .. "/Data/TattooPassives.lua").nodes) do
		if tattoo.dn ~= "" then
			tattoos[#tattoos + 1] = tattoo
		end
	end
	table.sort(tattoos, function(a, b)
		return a.dn < b.dn
	end)
	write_file("tattoos", array(tattoos, function(tattoo)
		return string.format(
			'{"name":%s,"icon":%s,"active_effect_image":%s,"stats":%s,"target_type":%s,"target_value":%s,'
				.. '"min_connected":%s,"legacy":%s,"override_type":%s}',
			codec.str(tattoo.dn),
			codec.str(tattoo.icon),
			codec.str(tattoo.activeEffectImage),
			array(tattoo.sd, codec.str),
			codec.str(tattoo.targetType),
			codec.str(tattoo.targetValue),
			codec.num(tattoo.MinimumConnected),
			tattoo.legacy and "true" or "false",
			codec.str(tattoo.overrideType)
		)
	end))
end

export_legion()
if game == "poe1" then
	export_enchantments()
	export_cluster_jewels()
	export_crucible_mods()
	export_tattoos()
end
