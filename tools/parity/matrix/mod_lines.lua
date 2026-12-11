-- Modifier lines of the current game data that upstream parses fully, one per wording.
local mod_lines = {}

--- Tables of `data` that hold modifier lines as list entries.
local DATA_TABLES = {
	"beastCraft",
	"clusterJewels",
	"crucible",
	"enchantments",
	"itemMods",
	"masterMods",
	"necropolisMods",
	"pantheons",
	"questRewards",
	"veiledMods",
}

--- Named fields of these tables that hold a modifier line.
local LINE_FIELDS = { line = true, Stat = true }

local ITEM_LINE_FIELDS = { "enchantModLines", "explicitModLines", "implicitModLines", "runeModLines" }

--- Replaces each number with `#`.
function mod_lines.wording(line)
	return (line:gsub("%d+%.?%d*", "#"))
end

local function add_text(lines, text)
	for line in text:gmatch("[^\n]+") do
		lines[itemLib.applyRange(line, 1)] = true
	end
end

local function add_table(lines, tbl, seen)
	if seen[tbl] then
		return
	end
	seen[tbl] = true
	for key, value in pairs(tbl) do
		if type(value) == "table" then
			add_table(lines, value, seen)
		elseif type(value) == "string" and (type(key) == "number" or LINE_FIELDS[key]) then
			add_text(lines, value)
		end
	end
end

local function add_nodes(lines, nodes)
	for _, node in pairs(nodes) do
		add_table(lines, node.sd or {}, {})
		for _, option in pairs(type(node.options) == "table" and node.options or {}) do
			if type(option) == "table" then
				add_table(lines, option.sd or option.stats or {}, {})
			end
		end
	end
end

local function collect()
	local lines = {}
	for _, name in ipairs(DATA_TABLES) do
		if data[name] then
			add_table(lines, data[name], {})
		end
	end
	for _, base in pairs(data.itemBases) do
		add_text(lines, base.implicit or "")
	end
	for _, list in pairs(data.uniques) do
		for _, raw in pairs(list) do
			local item = new("Item"):Item(raw, "UNIQUE", true)
			for _, field in ipairs(item.base and ITEM_LINE_FIELDS or {}) do
				for _, mod_line in ipairs(item[field] or {}) do
					add_text(lines, mod_line.line)
				end
			end
		end
	end
	local tree = build.spec.tree
	add_nodes(lines, tree.nodes)
	for _, effect in pairs(tree.masteryEffects or {}) do
		add_table(lines, effect.sd or effect.stats or {}, {})
	end
	add_nodes(lines, tree.legion.nodes)
	add_nodes(lines, tree.legion.additions)
	add_nodes(lines, tree.tattoo and tree.tattoo.nodes or {})
	return lines
end

--- Sum of the numbers of a line. A larger roll is more likely to change the output.
local function magnitude(line)
	local sum = 0
	for number in line:gmatch("%d+%.?%d*") do
		sum = sum + tonumber(number)
	end
	return sum
end

local function add_names(names, single, list)
	if type(single) == "string" then
		names[single] = true
	end
	for _, name in pairs(type(list) == "table" and list or {}) do
		names[name] = true
	end
end

--- Collects the names that gate a modifier: conditions and multipliers of the player and the enemy,
--- skills, and the modifier itself.
local function collect_gates(mod, gates)
	gates.mods[mod.name] = true
	for _, tag in ipairs(mod) do
		local group
		if tag.type == "Condition" or tag.type == "ActorCondition" then
			group = tag.actor == "enemy" and gates.enemy_conditions or gates.conditions
			add_names(group, tag.var, tag.varList)
		elseif tag.type == "Multiplier" or tag.type == "MultiplierThreshold" then
			group = tag.actor == "enemy" and gates.enemy_multipliers or gates.multipliers
			add_names(group, tag.var, tag.varList)
		elseif tag.type == "PerStat" or tag.type == "PercentStat" or tag.type == "StatThreshold" then
			add_names(gates.stats, tag.stat, tag.statList)
		elseif tag.type == "SkillName" then
			add_names(gates.skills, tag.skillName, tag.skillNameList)
		elseif tag.type == "SkillId" and tag.skillId and data.skills[tag.skillId] then
			gates.skills[data.skills[tag.skillId].name] = true
		end
	end
	local value = mod.value
	if type(value) == "table" and type(value.mod) == "table" then
		collect_gates(value.mod, gates)
	end
end

local function sorted(set)
	local list = {}
	for name in pairs(set) do
		list[#list + 1] = name
	end
	table.sort(list)
	return list
end

--- Returns the sorted names that gate the modifiers of some lines, by group.
function mod_lines.gates(lines)
	local gates = {
		conditions = {},
		enemy_conditions = {},
		enemy_multipliers = {},
		mods = {},
		multipliers = {},
		skills = {},
		stats = {},
	}
	for _, line in ipairs(lines) do
		local mods, extra = modLib.parseMod(line)
		for _, mod in ipairs(not extra and mods or {}) do
			collect_gates(mod, gates)
		end
	end
	for group, names in pairs(gates) do
		gates[group] = sorted(names)
	end
	return gates
end

--- Returns the lines in wording order: `{ wording, line, gates }`. A gate group is a sorted list.
function mod_lines.all()
	local by_wording = {}
	for line in pairs(collect()) do
		local wording = mod_lines.wording(line)
		local best = by_wording[wording]
		if not best or magnitude(line) > magnitude(best) or (magnitude(line) == magnitude(best) and line < best) then
			local mods, extra = modLib.parseMod(line)
			if mods and #mods > 0 and not extra then
				by_wording[wording] = line
			end
		end
	end
	local list = {}
	for _, wording in ipairs(sorted(by_wording)) do
		local line = by_wording[wording]
		list[#list + 1] = { wording = wording, line = line, gates = mod_lines.gates({ line }) }
	end
	return list
end

return mod_lines
