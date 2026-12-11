-- Keystones, ascendancy nodes, and mastery effects as `Spec` elements of a build.
local mod_lines = require("matrix.mod_lines")

local passives = {}

local function spec_xml(spec, nodes, mastery)
	local ids = {}
	for id in pairs(spec.allocNodes) do
		ids[#ids + 1] = id
	end
	for _, id in ipairs(nodes) do
		ids[#ids + 1] = id
	end
	table.sort(ids)
	return string.format(
		'<Spec title="Matrix" treeVersion="%s" classId="%d" ascendClassId="%d" secondaryAscendClassId="%d"'
			.. ' nodes="%s" masteryEffects="%s"/>',
		spec.treeVersion,
		spec.curClassId,
		spec.curAscendClassId or 0,
		spec.curSecondaryAscendClassId or 0,
		table.concat(ids, ","),
		mastery or ""
	)
end

--- IDs of the path from the class start to a node, without the node.
local function path_ids(node)
	local ids = {}
	for _, step in ipairs(node.path) do
		if step ~= node then
			ids[#ids + 1] = step.id
		end
	end
	return ids
end

--- Build with the node, and the build without it.
local function allocation(spec, node)
	local ids = path_ids(node)
	local without = spec_xml(spec, ids)
	ids[#ids + 1] = node.id
	return {
		xml = spec_xml(spec, ids),
		without = without,
		class = spec.curClassName,
		ascendancy = spec.curAscendClassName,
		distance = #ids,
		lines = node.sd,
	}
end

local function class_ids(spec)
	local ids = {}
	for id, class in pairs(spec.tree.classes) do
		if class.startNodeId and spec.nodes[class.startNodeId] then
			ids[#ids + 1] = id
		end
	end
	table.sort(ids)
	return ids
end

local function add_shortest(best, id, entry)
	if not best[id] or entry.distance < best[id].distance then
		best[id] = entry
	end
end

local function add_keystones(spec, best)
	for _, node in pairs(spec.nodes) do
		if node.type == "Keystone" and node.path and not node.ascendancyName then
			add_shortest(best, "keystone/" .. node.dn, allocation(spec, node))
		end
	end
end

--- Adds the effects of the masteries. A mastery needs a notable of its group.
local function add_masteries(spec, best)
	for _, node in pairs(spec.nodes) do
		if node.type == "Mastery" and node.masteryEffects then
			local notable
			for _, other in ipairs(node.linked) do
				if other.path and (not notable or #other.path < #notable.path) then
					notable = other
				end
			end
			for _, effect in ipairs(notable and node.masteryEffects or {}) do
				local ids = path_ids(notable)
				ids[#ids + 1] = notable.id
				local without = spec_xml(spec, ids)
				ids[#ids + 1] = node.id
				add_shortest(best, "mastery/" .. table.concat(effect.stats, " / "):gsub("\n", " "), {
					xml = spec_xml(spec, ids, string.format("{%d,%d}", node.id, effect.effect)),
					without = without,
					class = spec.curClassName,
					ascendancy = spec.curAscendClassName,
					distance = #ids,
					lines = effect.stats,
				})
			end
		end
	end
end

local function add_ascendancy(spec, best, ascendancy)
	for _, node in pairs(spec.nodes) do
		if node.ascendancyName == ascendancy and node.type ~= "AscendClassStart" and node.path then
			add_shortest(best, "ascendancy/" .. ascendancy .. "/" .. node.dn, allocation(spec, node))
		end
	end
end

--- Returns the passives in ID order: `{ id, xml, without, class, ascendancy, gates }`.
function passives.all()
	local spec = build.spec
	local best = {}
	for _, class_id in ipairs(class_ids(spec)) do
		spec:SelectClass(class_id)
		add_keystones(spec, best)
		add_masteries(spec, best)
		for index, ascendancy in pairs(spec.tree.classes[class_id].classes) do
			if index ~= 0 and ascendancy.startNodeId then
				spec:SelectAscendClass(index)
				add_ascendancy(spec, best, ascendancy.name)
			end
		end
		spec:SelectAscendClass(0)
		for index, ascendancy in pairs(spec.tree.alternate_ascendancies or {}) do
			spec:SelectSecondaryAscendClass(index)
			add_ascendancy(spec, best, ascendancy.id or ascendancy.name)
			spec:SelectSecondaryAscendClass(0)
		end
	end
	local list = {}
	for id, entry in pairs(best) do
		list[#list + 1] = {
			id = id,
			xml = entry.xml,
			without = entry.without,
			class = entry.class,
			ascendancy = entry.ascendancy,
			gates = mod_lines.gates(entry.lines or {}),
		}
	end
	table.sort(list, function(a, b)
		return a.id < b.id
	end)
	return list
end

return passives
