-- One-filter Large-radius seed scans using the upstream Timeless Jewel reader.
local M = {}

local function socket_for(build)
	local sockets = build.spec.tree.sockets
	local selected
	for id in pairs(build.spec.allocNodes) do
		local socket = sockets[id]
		if socket and socket.group and not socket.isProxy and not socket.group.isProxy
			and not socket.ascendancyName and socket.nodesInRadius then
			selected = math.min(selected or id, id)
		end
	end
	return assert(selected, "no allocated jewel socket")
end

local function radius_nodes(tree, socket, jewel_type)
	local nodes = {}
	for id, node in pairs(tree.sockets[socket].nodesInRadius[3]) do
		local index = data.nodeIDList[id]
		if index and not node.ascendancyName
			and (node.type == "Notable" or (jewel_type == 1 and node.type == "Normal")) then
			nodes[#nodes + 1] = id
		end
	end
	table.sort(nodes)
	assert(#nodes > 0, "no timeless passives around socket " .. socket)
	return nodes
end

local function mod_value(tree, mod_id)
	for _, list in ipairs({ tree.legion.additions, tree.legion.nodes }) do
		for index, mod in ipairs(list) do
			if mod.id == mod_id then
				local offset = list == tree.legion.nodes and data.timelessJewelAdditions or 0
				return index - 1 + offset
			end
		end
	end
	error("unknown timeless mod " .. mod_id)
end

local function node_matches(entry, wanted)
	local length = #entry
	if length == 6 or length == 8 then
		for index = 1, length / 2 do
			if entry[index] == wanted then
				return true
			end
		end
		return false
	end
	return entry[1] == wanted
end

local function scan(nodes, jewel_type, wanted, first, last)
	local matches = {}
	for seed = first, last do
		local hits = {}
		for _, node in ipairs(nodes) do
			if node_matches(data.readLUT(seed, node, jewel_type), wanted) then
				hits[#hits + 1] = node
			end
		end
		if #hits > 0 then
			matches[#matches + 1] = { seed = seed, hits = hits }
		end
	end
	table.sort(matches, function(a, b)
		return #a.hits == #b.hits and a.seed < b.seed or #a.hits > #b.hits
	end)
	return #matches
end

local function measure(tree, socket, jewel_type, mod_id, prefix, now_ms, emit, iterations)
	local first, last = data.timelessJewelSeedMin[jewel_type], data.timelessJewelSeedMax[jewel_type]
	local function search()
		local nodes = radius_nodes(tree, socket, jewel_type)
		return scan(nodes, jewel_type, mod_value(tree, mod_id), first, last)
	end
	-- Equipped jewels can have populated the LUT during earlier build loads.
	data.timelessJewelLUTs[jewel_type] = nil
	local start = now_ms()
	local matches = search()
	local cold_ms = now_ms() - start
	assert(matches > 0, "no matches for " .. mod_id)
	-- The first scan also preloads every per-node Glorious Vanity table for the warm passes.
	local total = 0
	for _ = 1, iterations do
		start = now_ms()
		local warm_matches = search()
		total = total + now_ms() - start
		assert(warm_matches == matches, "timeless match count changed")
	end
	emit(prefix .. "_seeds", last - first + 1)
	emit(prefix .. "_ms", total / iterations)
	emit(prefix .. "_cold_ms", cold_ms)
	emit(prefix .. "_matches", matches)
	emit(prefix .. "_mod", mod_id)
end

function M.run(build, now_ms, emit, iterations)
	local socket = socket_for(build)
	local tree = build.spec.tree
	emit("timeless_socket", socket)
	measure(tree, socket, 2, "karui_notable_add_double_damage", "timeless_lp", now_ms, emit, iterations)
	measure(tree, socket, 1, "vaal_notable_fire_damage_1", "timeless_gv", now_ms, emit, iterations)
end

return M
