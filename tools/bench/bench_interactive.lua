-- Upstream misc calculator workloads for the active build.
local M = {}
-- Match the depth and candidate limits of the desktop heatmap.
local max_path_points, max_candidates = 10, 256

local function candidate_paths(build)
	local candidates = {}
	local granted = build.calcsTab.mainEnv.grantedPassives
	for id, node in pairs(build.spec.nodes) do
		if not node.alloc and not granted[id] and not node.ascendancyName
			and (node.type == "Notable" or node.type == "Keystone")
			and node.path and node.pathDist <= max_path_points then
			candidates[#candidates + 1] = node
		end
	end
	table.sort(candidates, function(a, b)
		return a.pathDist == b.pathDist and a.id < b.id or a.pathDist < b.pathDist
	end)
	for index = #candidates, max_candidates + 1, -1 do
		candidates[index] = nil
	end
	return candidates
end

local function stat_key(baseline)
	return baseline.CombinedDPS and "CombinedDPS" or "TotalDPS"
end

local function heatmap(build)
	local calculate, baseline = build.calcsTab:GetMiscCalculator()
	local stat = stat_key(baseline)
	local deltas, candidates = {}, candidate_paths(build)
	for _, node in ipairs(candidates) do
		local add = {}
		for _, path_node in ipairs(node.path) do
			if not path_node.alloc then
				add[path_node] = true
			end
		end
		deltas[node.id] = assert(calculate({ addNodes = add })[stat]) - baseline[stat]
	end
	return #candidates
end

local function anoint_candidates(build, amulet)
	local items = build.itemsTab
	local excluded, candidates, seen = {}, {}, {}
	for _, slot in pairs(items.activeItemSet) do
		local item = type(slot) == "table" and slot.selItemId and items.items[slot.selItemId]
		if item and item ~= amulet then
			for _, name in ipairs(items:getAnoint(item)) do
				excluded[name:lower()] = true
			end
		end
	end
	local ids = {}
	for id, node in pairs(build.spec.tree.nodes) do
		if node.type == "Notable" and not node.ascendancyName and node.recipe and #node.recipe > 0 then
			ids[#ids + 1] = id
		end
	end
	table.sort(ids)
	for _, id in ipairs(ids) do
		local node = build.spec.tree.nodes[id]
		local name = node.dn:lower()
		if not seen[name] and not excluded[name] and not build.spec.allocNodes[id] then
			candidates[#candidates + 1] = node
		end
		seen[name] = true
	end
	return candidates
end

local function anoint(build, game)
	local items = build.itemsTab
	local amulet = items.items[items.activeItemSet.Amulet.selItemId]
	local candidates = anoint_candidates(build, amulet)
	local previous_item, previous_slot = items.displayItem, items.anointEnchantSlot
	local base = game == "poe1" and "Jade Amulet" or "Azure Amulet"
	items.displayItem = amulet or new("Item"):Item("Rarity: NORMAL\n" .. base)
	items.anointEnchantSlot = 1
	local calculate, baseline = build.calcsTab:GetMiscCalculator()
	local stat = stat_key(baseline)
	local results = {}
	for _, node in ipairs(candidates) do
		local item = items:anointItem(node)
		local after = calculate({ repSlotName = "Amulet", repItem = item })
		results[#results + 1] = { id = node.id, delta = assert(after[stat]) - baseline[stat] }
	end
	table.sort(results, function(a, b)
		return a.delta == b.delta and a.id < b.id or a.delta > b.delta
	end)
	items.displayItem, items.anointEnchantSlot = previous_item, previous_slot
	return #candidates
end

function M.measure(prefix, now_ms, emit, iterations, run)
	local count, total = run(), 0
	assert(count > 0, prefix .. " has no candidates")
	for _ = 1, iterations do
		local start = now_ms()
		local next_count = run()
		total = total + now_ms() - start
		assert(next_count == count, prefix .. " candidate count changed")
	end
	emit(prefix .. "_nodes", count)
	emit(prefix .. "_ms", total / iterations)
end

function M.run(build, game, now_ms, emit, iterations)
	M.measure("node_power", now_ms, emit, iterations, function()
		return heatmap(build)
	end)
	M.measure("anoint", now_ms, emit, iterations, function()
		return anoint(build, game)
	end)
end

return M
