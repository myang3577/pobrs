-- Exports a normalized `PassiveTreeData` JSON bundle from an upstream PoB `TreeData/<ver>/tree.lua`.
-- Run inside the pobrs-lua-parity Docker image (see export_tree.sh):
--   POB_GAME=poe1 TREE_VERSION=3_30 POB_COMMIT=<sha> TREE_LUA=/pob/src/TreeData/3_30/tree.lua \
--     TREE_OUT=/out/tree.json luajit /tools/export_tree.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local tree_version = assert(os.getenv("TREE_VERSION"), "TREE_VERSION must be set")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local tree_lua = assert(os.getenv("TREE_LUA"), "TREE_LUA must be set")
local out_path = assert(os.getenv("TREE_OUT"), "TREE_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

local data = dofile(tree_lua)

-- The values of a list whose indexes can start at 0, in index order. Trees before 3.10 come from
-- JSON arrays, and upstream reads their lists with `pairs`.
local function list_values(list)
	local keys = {}
	for key in pairs(list or {}) do
		if type(key) == "number" then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	local values = {}
	for i, key in ipairs(keys) do
		values[i] = list[key]
	end
	return values
end

-- Converts a tree before 3.10 to the layout of later trees, as upstream `PassiveTree.lua` reads
-- both: short node fields (`dn`, `sd`, `g`, `o`, `oidx`, `spc`, `ks`, `not`, `m`), groups with
-- `n` and `oo`, and classes keyed from 0 with their ascendancies in `classes` and their base
-- attributes in `characterData`. Tree 2.6 also keys its nodes by position instead of by id.
local function migrate_legacy_layout(tree)
	local classes = {}
	for key, class in pairs(tree.classes) do
		local attributes = tree.characterData[key] or {}
		classes[key + 1] = {
			name = class.name,
			base_str = attributes.base_str,
			base_dex = attributes.base_dex,
			base_int = attributes.base_int,
			ascendancies = list_values(class.classes),
		}
	end
	tree.classes = classes
	local nodes = {}
	for _, node in pairs(tree.nodes) do
		if type(node) == "table" and node.id ~= nil then
			local stats = list_values(node.sd)
			local granted = node.passivePointsGranted or 0
			-- Upstream adds this line to the nodes of trees before 3.10.
			if granted > 0 then
				stats[#stats + 1] = "Grants "
					.. granted
					.. " Passive Skill Point"
					.. (granted > 1 and "s" or "")
			end
			nodes[node.id] = {
				skill = node.id,
				name = node.dn,
				stats = stats,
				group = node.g,
				orbit = node.o,
				orbitIndex = node.oidx,
				out = list_values(node.out),
				["in"] = list_values(node["in"]),
				icon = node.icon,
				classStartIndex = node.spc and node.spc[0],
				isKeystone = node.ks or nil,
				isNotable = node["not"] or nil,
				isMastery = node.m or nil,
				isJewelSocket = node.isJewelSocket or nil,
				isAscendancyStart = node.isAscendancyStart or nil,
				isMultipleChoiceOption = node.isMultipleChoiceOption or nil,
				ascendancyName = node.ascendancyName,
				grantedPassivePoints = granted,
				reminderText = node.reminderText,
				flavourText = node.flavourText,
			}
		end
	end
	tree.nodes = nodes
	for _, group in pairs(tree.groups) do
		group.nodes = list_values(group.n)
		local orbits = {}
		for orbit, used in pairs(group.oo or {}) do
			if used then
				orbits[#orbits + 1] = orbit
			end
		end
		group.orbits = orbits
	end
end

if data.characterData ~= nil then
	assert(game == "poe1", "only PoE 1 trees before 3.10 have characterData")
	migrate_legacy_layout(data)
end

-- The node slots of each PoE 1 orbit, as `pob-data-gen` lays out every tree
-- (`tree/layout.rs`). Upstream `CalcOrbitAngles` puts 16 and 40 slots at fixed angles.
local POE1_SKILLS_PER_ORBIT = { 1, 6, 16, 16, 40, 72, 72 }
local POE1_ORBIT_RADII = { 0, 82, 162, 335, 493, 662, 846 }
-- Trees before 3.16 have no constants. Upstream uses the orbits of 3.6 for them.
local LEGACY_SKILLS_PER_ORBIT = { 1, 6, 12, 12, 40 }

local function orbit_angles(slots)
	if slots == 16 then
		return { 0, 30, 45, 60, 90, 120, 135, 150, 180, 210, 225, 240, 270, 300, 315, 330 }
	elseif slots == 40 then
		return {
			0, 10, 20, 30, 40, 45, 50, 60, 70, 80, 90, 100, 110, 120, 130, 135, 140, 150, 160, 170,
			180, 190, 200, 210, 220, 225, 230, 240, 250, 260, 270, 280, 290, 300, 310, 315, 320, 330,
			340, 350,
		}
	end
	local angles = {}
	for i = 0, slots - 1 do
		angles[i + 1] = 360 * i / slots
	end
	return angles
end

-- Trees before 3.17 have 12 slots on orbits 2 and 3. Every one of those angles is also a slot of
-- the 16 slots of later trees, so the export writes each orbit index as the later slot at the
-- same angle, and every tree uses one layout.
local function normalize_orbit_indexes(tree)
	local skills_per_orbit = tree.constants and tree.constants.skillsPerOrbit or LEGACY_SKILLS_PER_ORBIT
	for orbit, radius in ipairs(tree.constants and tree.constants.orbitRadii or {}) do
		assert(radius == POE1_ORBIT_RADII[orbit], "orbit " .. (orbit - 1) .. " has another radius")
	end
	for orbit, slots in ipairs(skills_per_orbit) do
		local target = POE1_SKILLS_PER_ORBIT[orbit]
		if slots ~= target then
			local from, to = orbit_angles(slots), orbit_angles(assert(target, "unknown orbit " .. orbit))
			local index_of = {}
			for i, angle in ipairs(to) do
				index_of[angle] = i - 1
			end
			for id, node in pairs(tree.nodes) do
				if type(id) == "number" and node.orbit == orbit - 1 then
					local angle = from[(node.orbitIndex or 0) + 1]
					node.orbitIndex = assert(
						index_of[angle],
						string.format("node %d: no slot at %s degrees on orbit %d", id, tostring(angle), orbit - 1)
					)
				end
			end
		end
	end
end

-- Trees before 3.21 have no group backgrounds. Upstream `PassiveTreeView.lua` picks the art of a
-- group from its orbits 3, 2, and 1, and draws none behind proxy and ascendancy groups.
local function add_orbit_group_backgrounds(tree)
	for _, group in pairs(tree.groups) do
		if group.background ~= nil then
			return
		end
	end
	local ascendancy_groups = {}
	for id, node in pairs(tree.nodes) do
		if type(id) == "number" and node.ascendancyName ~= nil and node.group ~= nil then
			ascendancy_groups[node.group] = true
		end
	end
	for id, group in pairs(tree.groups) do
		local has = {}
		for _, orbit in pairs(group.orbits or {}) do
			has[orbit] = true
		end
		if group.isProxy or ascendancy_groups[id] then
			group.background = nil
		elseif has[3] then
			group.background = { image = "PSGroupBackground3", isHalfImage = true }
		elseif has[2] then
			group.background = { image = "PSGroupBackground2" }
		elseif has[1] then
			group.background = { image = "PSGroupBackground1" }
		end
	end
end

if game == "poe1" then
	normalize_orbit_indexes(data)
	add_orbit_group_backgrounds(data)
end

local ESCAPES = {
	["\\"] = "\\\\",
	['"'] = '\\"',
	["\b"] = "\\b",
	["\f"] = "\\f",
	["\n"] = "\\n",
	["\r"] = "\\r",
	["\t"] = "\\t",
}

local function str(val)
	local escaped = val:gsub('[%c\\"]', function(ch)
		return ESCAPES[ch] or string.format("\\u%04x", ch:byte())
	end)
	return '"' .. escaped .. '"'
end

local function num(val)
	return string.format("%d", val)
end

local function opt_num(val)
	return val == nil and "null" or num(val)
end

local function opt_str(val)
	return (type(val) == "string" and val ~= "") and str(val) or "null"
end

local function coord(val)
	return string.format("%.17g", val)
end

local function array(items, fmt)
	local parts = {}
	for i, item in ipairs(items) do
		parts[i] = fmt(item)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

-- Encodes an optional non-empty string field on a JSON object.
local function encode_opt_str_field(key, val)
	if type(val) ~= "string" or val == "" then
		return ""
	end
	return "," .. str(key) .. ":" .. str(val)
end

local function sorted_ids(tbl)
	local ids = {}
	for id in pairs(tbl) do
		if type(id) == "number" then
			ids[#ids + 1] = id
		end
	end
	table.sort(ids)
	return ids
end

local function sorted_set(set)
	local list = {}
	for id in pairs(set) do
		list[#list + 1] = id
	end
	table.sort(list)
	return list
end

-- Decorative image-only nodes (PoE 2) are not part of the allocatable graph.
local function is_graph_node(node)
	return not node.isOnlyImage
end

-- PoE 1 stores edges in `out`/`in` (node ids). PoE 2 stores `connections` ({ id, orbit }).
local function declared_out(node)
	local ids = {}
	for _, id in ipairs(node.out or {}) do
		ids[#ids + 1] = tonumber(id)
	end
	for _, conn in ipairs(node.connections or {}) do
		ids[#ids + 1] = conn.id
	end
	return ids
end

-- Proxy nodes and every node in a proxy group (unmounted cluster jewel sockets) are not on the
-- base tree, matching upstream `PassiveTree.lua` and `PassiveTreeView.lua`.
local function is_proxy(node, groups)
	return node.isProxy == true
		or (node.group ~= nil and groups[node.group] ~= nil and groups[node.group].isProxy == true)
end

local function build_edges(nodes, groups)
	local out_edges, in_edges = {}, {}
	for id in pairs(nodes) do
		out_edges[id], in_edges[id] = {}, {}
	end
	local function link(from, to)
		if
			from ~= to
			and nodes[from]
			and nodes[to]
			and not is_proxy(nodes[from], groups)
			and not is_proxy(nodes[to], groups)
		then
			out_edges[from][to] = true
			in_edges[to][from] = true
		end
	end
	for id, node in pairs(nodes) do
		for _, to in ipairs(declared_out(node)) do
			link(id, to)
		end
		for _, from in ipairs(node["in"] or {}) do
			link(tonumber(from), id)
		end
	end
	return out_edges, in_edges
end

local function node_kind(node)
	if node.classStartIndex ~= nil or node.classesStart ~= nil then
		return "class_start"
	elseif node.isAscendancyStart then
		return "ascendancy_start"
	elseif node.isMastery then
		return "mastery"
	elseif node.isJewelSocket then
		return "jewel_socket"
	elseif node.isKeystone then
		return "keystone"
	elseif node.isNotable then
		return "notable"
	end
	return "normal"
end

-- PoE 1 mastery nodes list the selectable effects as `{ effect = <id>, stats = { ... } }`.
local function mastery_effect_ids(node)
	local ids = {}
	for _, fx in ipairs(node.masteryEffects or {}) do
		ids[#ids + 1] = fx.effect
	end
	return ids
end

-- Effect ids are global. Upstream `PassiveTree.lua` keeps the first stats it sees for an id, so
-- every node must list the same stats for the same id.
local function collect_mastery_effects(nodes)
	local effects = {}
	for _, id in ipairs(sorted_ids(nodes)) do
		for _, fx in ipairs(nodes[id].masteryEffects or {}) do
			local known = effects[fx.effect]
			assert(
				known == nil or table.concat(known, "\n") == table.concat(fx.stats, "\n"),
				"mastery effect " .. fx.effect .. " has different stats on node " .. id
			)
			effects[fx.effect] = known or fx.stats
		end
	end
	return effects
end

-- The options of the PoE 2 attribute nodes (`isAttribute`), in upstream order. Every attribute
-- node offers the same options. An option with `unlockedBy` needs one of those nodes allocated
-- (`PassiveSpec:SwitchAttributeNode`).
local function collect_attribute_options(nodes)
	local options, first
	for _, id in ipairs(sorted_ids(nodes)) do
		local node = nodes[id]
		if node.isAttribute then
			local parts = {}
			for i, option in ipairs(node.options) do
				parts[i] = string.format(
					'{"name":%s,"stats":%s,"unlocked_by":%s%s}',
					str(option.name),
					array(option.stats or {}, str),
					array(option.unlockedBy or {}, num),
					encode_opt_str_field("icon", option.icon)
				)
			end
			local encoded = "[" .. table.concat(parts, ",") .. "]"
			assert(
				options == nil or options == encoded,
				"attribute node " .. id .. " has other options than node " .. tostring(first)
			)
			options, first = encoded, id
		end
	end
	return options
end

local function encode_mastery_effects(effects)
	local parts = {}
	for _, id in ipairs(sorted_ids(effects)) do
		parts[#parts + 1] = string.format('"%d":%s', id, array(effects[id], str))
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Ascendant choice nodes (`isMultipleChoiceOption`) can be granted by name (`PassiveTree.lua:624`).
local function encode_multiple_choice(node)
	return node.isMultipleChoiceOption and ',"multiple_choice_option":true' or ""
end

-- A PoE 2 notable that holds a jewel, such as the Lich Crystalline Phylactery. Upstream draws it
-- as a socket (`PassiveTreeView.lua`, `node.containJewelSocket`).
local function encode_contain_jewel_socket(node)
	return node.containJewelSocket and ',"contain_jewel_socket":true' or ""
end

-- Switchable nodes (PoE 2) list the stats that replace the node for a class or ascendancy.
-- Options without stats keep the node stats, so they are not exported.
local function encode_options(node)
	if not node.isSwitchable then
		return ""
	end
	local names = {}
	for name, option in pairs(node.options or {}) do
		if type(name) == "string" and option.stats ~= nil then
			names[#names + 1] = name
		end
	end
	table.sort(names)
	local parts = {}
	for _, name in ipairs(names) do
		local option = node.options[name]
		parts[#parts + 1] = string.format(
			"%s:{\"name\":%s,\"stats\":%s}",
			str(name),
			str(option.name or node.name or ""),
			array(option.stats, str)
		)
	end
	if #parts == 0 then
		return ""
	end
	return ',"options":{' .. table.concat(parts, ",") .. "}"
end

-- The choices of a PoE 2 multiple-choice variant node (`isMultipleChoiceVariant`), in upstream
-- order. The chosen variant replaces the name and the stats of the node (`SwitchVariantNode`).
local function encode_variants(node)
	if not node.isMultipleChoiceVariant then
		return ""
	end
	local parts = {}
	for i, option in ipairs(node.options) do
		parts[i] = string.format(
			'{"effect_id":%s,"name":%s,"stats":%s%s}',
			num(option.effectId),
			str(option.name),
			array(option.stats or {}, str),
			encode_opt_str_field("icon", option.icon)
		)
	end
	return ',"variants":[' .. table.concat(parts, ",") .. "]"
end

-- The variant that a PoE 2 node needs on a multiple-choice node to show (`variantRequirement`).
-- A requirement without an effect is a preview that shows only while no variant is chosen.
local function encode_variant_requirement(node)
	local requirement = node.variantRequirement
	if requirement == nil then
		return ""
	end
	return string.format(
		',"variant_requirement":{"node_id":%s,"effect_id":%s}',
		num(requirement.nodeId),
		opt_num(requirement.effectId)
	)
end

-- The frame art of a PoE 2 node whose frame differs from the frame of its type
-- (`PassiveTree:ProcessNode` prefers `node.nodeOverlay` to `tree.nodeOverlay[node.type]`).
local function encode_node_overlay(node)
	local overlay = node.nodeOverlay
	if overlay == nil then
		return ""
	end
	return string.format(
		',"node_overlay":{"alloc":%s,"path":%s,"unalloc":%s}',
		str(assert(overlay.alloc, "nodeOverlay has no alloc")),
		str(assert(overlay.path, "nodeOverlay has no path")),
		str(assert(overlay.unalloc, "nodeOverlay has no unalloc"))
	)
end

-- Blight oil (PoE 1) or Distilled Emotion (PoE 2) anoint recipe names, in upstream order.
local function encode_recipe(node)
	if type(node.recipe) ~= "table" or #node.recipe == 0 then
		return ""
	end
	local items = {}
	for _, entry in ipairs(node.recipe) do
		if type(entry) == "string" and entry ~= "" then
			items[#items + 1] = entry
		end
	end
	if #items == 0 then
		return ""
	end
	return ',"recipe":' .. array(items, str)
end

-- Encodes optional PoE 2 class or ascendancy background coordinates and image identifier.
local function encode_ascendancy_background(bg)
	if
		type(bg) ~= "table"
		or type(bg.image) ~= "string"
		or bg.image == ""
		or bg.x == nil
		or bg.y == nil
		or bg.width == nil
		or bg.height == nil
	then
		return ""
	end
	return string.format(
		',"background":{"x":%s,"y":%s,"width":%s,"height":%s,"image":%s}',
		coord(bg.x),
		coord(bg.y),
		coord(bg.width),
		coord(bg.height),
		str(bg.image)
	)
end

-- Encodes optional PoE 1 group background image metadata.
local function encode_group_background(bg)
	if type(bg) ~= "table" or type(bg.image) ~= "string" or bg.image == "" then
		return ""
	end
	return string.format(
		',"background":{"image":%s,"is_half_image":%s}',
		str(bg.image),
		bg.isHalfImage and "true" or "false"
	)
end

-- Encodes optional tooltip text lines. PoE 1 stores a list of lines and PoE 2 stores one string
-- with embedded line breaks.
local function encode_text_lines_field(key, val)
	local lines = {}
	if type(val) == "string" then
		local text = val:gsub("\r\n", "\n"):gsub("\n$", "")
		for line in (text .. "\n"):gmatch("(.-)\n") do
			lines[#lines + 1] = line
		end
	elseif type(val) == "table" then
		for _, line in ipairs(val) do
			if type(line) == "string" then
				lines[#lines + 1] = line:gsub("\r\n", "\n"):gsub("\n$", "")
			end
		end
	end
	local has_text = false
	for _, line in ipairs(lines) do
		if line ~= "" then
			has_text = true
			break
		end
	end
	if not has_text then
		return ""
	end
	return "," .. str(key) .. ":" .. array(lines, str)
end

-- The nodes that must be allocated before a path reaches a PoE 2 node (`PassiveSpec.lua:1435`).
local function unlock_nodes(node)
	return node.unlockConstraint and node.unlockConstraint.nodes or {}
end

-- The ascendancy of an Oracle unlock constraint, which selects the Oracle tooltip art
-- (`PassiveTreeView:AddNodeName`). Other unlock constraints have none.
local function unlock_ascendancy(node)
	return node.unlockConstraint and node.unlockConstraint.ascendancy
end

-- The signed orbits of the PoE 2 connections of the node that are not 0, for the connections
-- that the graph keeps. Upstream draws them as arcs (`PassiveTree:BuildConnector`).
local function encode_connection_orbits(node, out_ids)
	local parts = {}
	for _, conn in ipairs(node.connections or {}) do
		if conn.orbit ~= 0 and out_ids[conn.id] then
			parts[#parts + 1] = string.format('"%d":%d', conn.id, conn.orbit)
		end
	end
	return #parts > 0 and (',"connection_orbits":{' .. table.concat(parts, ",") .. "}") or ""
end

local function encode_node(id, node, out_ids, in_ids, groups)
	return string.format(
		'{"id":%s,"name":%s,"kind":%s,"ascendancy_name":%s,"class_start_index":%s,'
			.. '"group_id":%s,"orbit":%s,"orbit_index":%s,"out_edges":%s,"in_edges":%s,'
			.. '"stats":%s,"grant_passive_points":%s,"mastery_effect_ids":%s,"free_allocate":%s,'
			.. '"unlock_nodes":%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s%s}',
		num(id),
		str(node.name or ""),
		str(node_kind(node)),
		opt_str(node.ascendancyName),
		opt_num(node.classStartIndex),
		opt_num(not is_proxy(node, groups) and node.group or nil),
		opt_num(node.orbit),
		opt_num(node.orbitIndex),
		array(sorted_set(out_ids), num),
		array(sorted_set(in_ids), num),
		array(node.stats or {}, str),
		num(node.grantedPassivePoints or 0),
		array(mastery_effect_ids(node), num),
		-- PoE 2 ascendancy nodes that cost no point (`PassiveSpec.lua:1081`).
		node.isFreeAllocate and "true" or "false",
		array(unlock_nodes(node), num),
		encode_opt_str_field("unlock_ascendancy", unlock_ascendancy(node)),
		encode_multiple_choice(node),
		encode_contain_jewel_socket(node),
		encode_options(node),
		encode_variants(node),
		encode_variant_requirement(node),
		encode_recipe(node),
		encode_opt_str_field("icon", node.icon),
		encode_opt_str_field("inactive_icon", node.inactiveIcon),
		encode_opt_str_field("active_icon", node.activeIcon),
		encode_opt_str_field("active_effect_image", node.activeEffectImage),
		encode_node_overlay(node),
		-- PoE 2 connector art of the node, which its connectors use before the tree default
		-- (`PassiveTree:BuildConnector`).
		encode_opt_str_field("connection_art", node.connectionArt),
		encode_text_lines_field("reminder_text", node.reminderText),
		encode_text_lines_field("flavour_text", node.flavourText),
		encode_opt_str_field("string_id", node.stringId),
		encode_connection_orbits(node, out_ids)
	)
end

-- PoE 1 class ids are the 0-based `classStartIndex` (Lua key - 1).
-- PoE 2 re-keys classes by `class.integerId` (PassiveTree.lua:104).
local function class_id(key, class)
	if game == "poe2" and class.integerId ~= nil then
		return class.integerId
	end
	return game == "poe1" and key - 1 or key
end

-- Maps class names to the start node that lists them (PoE 2 shares one start node per class pair).
local function class_start_nodes(nodes)
	local by_index, by_name = {}, {}
	for _, id in ipairs(sorted_ids(nodes)) do
		local node = nodes[id]
		if node.classStartIndex ~= nil then
			by_index[node.classStartIndex] = id
		end
		for _, name in ipairs(node.classesStart or {}) do
			if by_name[name] == nil then
				by_name[name] = id
			end
		end
	end
	return by_index, by_name
end

-- PoE 2 ascendancies without nodes of their own, such as Abyssal Lich, by the ascendancy whose
-- nodes they use. Those nodes switch to them (`ascendancyReplacements` in `passivetree_ggg.lua`).
local function shared_ascendancy_nodes(nodes)
	local shared = {}
	for _, id in ipairs(sorted_ids(nodes)) do
		local node = nodes[id]
		for name, option in pairs(node.isSwitchable and node.options or {}) do
			if type(name) == "string" and option.ascendancyName == name and node.ascendancyName then
				shared[name] = node.ascendancyName
			end
		end
	end
	return shared
end

local function encode_class(key, class, start_by_index, start_by_name, shared)
	local id = class_id(key, class)
	local start = start_by_index[id] or start_by_name[class.name]
	local ascendancies = {}
	for i, asc in ipairs(class.ascendancies or {}) do
		local asc_id = asc.id or asc.name
		ascendancies[i] = string.format(
			'{"id":%s,"name":%s%s%s%s}',
			str(asc_id),
			str(asc.name),
			encode_opt_str_field("internal_id", asc.internalId),
			encode_opt_str_field("node_ascendancy", shared[asc_id]),
			encode_ascendancy_background(asc.background)
		)
	end
	return string.format(
		'{"id":%s,"name":%s,"base_str":%s,"base_dex":%s,"base_int":%s,"start_node":%s,"ascendancies":[%s]%s}',
		num(id),
		str(class.name),
		num(class.base_str or 0),
		num(class.base_dex or 0),
		num(class.base_int or 0),
		opt_num(start),
		table.concat(ascendancies, ","),
		encode_ascendancy_background(class.background)
	)
end

-- PoE 1 bloodlines. The URL secondary ascendancy ID is the Lua key. Bloodline nodes name the
-- upstream `id` in `ascendancyName`.
local function encode_alternate_ascendancy(key, asc, graph_nodes)
	local start
	for _, id in ipairs(sorted_ids(graph_nodes)) do
		local node = graph_nodes[id]
		if node.isAscendancyStart and node.ascendancyName == asc.id then
			start = id
			break
		end
	end
	return string.format(
		'{"id":%s,"upstream_id":%s,"name":%s,"start_node":%s}',
		num(key),
		str(asc.id),
		str(asc.name),
		opt_num(start)
	)
end

local function encode_group(id, group, graph_nodes)
	local members = {}
	for _, raw_id in ipairs(group.nodes or {}) do
		local nid = tonumber(raw_id)
		if nid and graph_nodes[nid] then
			members[#members + 1] = nid
		end
	end
	local orbits = {}
	for _, orbit in pairs(group.orbits or {}) do
		orbits[orbit] = true
	end
	return string.format(
		'{"id":%s,"x":%s,"y":%s,"orbits":%s,"nodes":%s%s}',
		num(id),
		coord(group.x),
		coord(group.y),
		array(sorted_set(orbits), num),
		array(members, num),
		encode_group_background(group.background)
	)
end

local graph_nodes = {}
for id, node in pairs(data.nodes) do
	if type(id) == "number" and is_graph_node(node) then
		graph_nodes[id] = node
	end
end
-- PoE 2 image-only nodes are the art in the middle of many groups. Upstream draws their
-- `activeEffectImage` faintly behind the group (`PassiveTreeView.lua`).
local image_nodes = {}
for id, node in pairs(data.nodes) do
	if type(id) == "number" and not is_graph_node(node) and node.activeEffectImage ~= nil then
		image_nodes[id] = node
	end
end

local function encode_image_node(id, node)
	return string.format(
		'{"id":%s,"group_id":%s,"orbit":%s,"orbit_index":%s,"image":%s,"unlock_nodes":%s}',
		num(id),
		num(assert(node.group, "image-only node has no group")),
		num(node.orbit or 0),
		num(node.orbitIndex or 0),
		str(node.activeEffectImage),
		array(unlock_nodes(node), num)
	)
end

local mastery_effects = collect_mastery_effects(graph_nodes)
local attribute_options = collect_attribute_options(graph_nodes)
local out_edges, in_edges = build_edges(graph_nodes, data.groups)
local start_by_index, start_by_name = class_start_nodes(graph_nodes)
local shared_nodes = shared_ascendancy_nodes(graph_nodes)

local function write_section(file, name, ids, source, encode)
	file:write('"', name, '":[')
	for i, id in ipairs(ids) do
		file:write(i > 1 and ",\n" or "\n", encode(id, source[id]))
	end
	file:write("\n]")
end

local file = assert(io.open(out_path, "w"))
file:write(
	string.format(
		'{"game":%s,"tree_version":%s,"upstream_commit":%s,\n',
		str(game),
		str(tree_version),
		str(upstream_commit)
	)
)
write_section(file, "classes", sorted_ids(data.classes), data.classes, function(key, class)
	return encode_class(key, class, start_by_index, start_by_name, shared_nodes)
end)
file:write(",\n")
if data.alternate_ascendancies ~= nil then
	local alternates = data.alternate_ascendancies
	write_section(file, "alternate_ascendancies", sorted_ids(alternates), alternates, function(key, asc)
		return encode_alternate_ascendancy(key, asc, graph_nodes)
	end)
	file:write(",\n")
end
write_section(file, "groups", sorted_ids(data.groups), data.groups, function(id, group)
	return encode_group(id, group, graph_nodes)
end)
file:write(",\n")
write_section(file, "nodes", sorted_ids(graph_nodes), graph_nodes, function(id, node)
	return encode_node(id, node, out_edges[id], in_edges[id], data.groups)
end)
if next(image_nodes) ~= nil then
	file:write(",\n")
	write_section(file, "image_nodes", sorted_ids(image_nodes), image_nodes, encode_image_node)
end
if attribute_options ~= nil then
	file:write(',\n"attribute_options":', attribute_options)
end
file:write(',\n"mastery_effects":', encode_mastery_effects(mastery_effects), "\n}\n")
file:close()

local effect_count = 0
for _ in pairs(mastery_effects) do
	effect_count = effect_count + 1
end
io.stderr:write(string.format("mastery_effects=%d\n", effect_count))
