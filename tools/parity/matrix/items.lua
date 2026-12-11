-- Uniques, item bases, and runes as items of a build.
local mod_lines = require("matrix.mod_lines")

local items = {}

local function parse(raw, rarity)
	return new("Item"):Item(raw, rarity, true)
end

--- Slot of an item. A PoE 2 mana flask goes in the second flask slot.
local function slot_of(item)
	if item.type == "Focus" then
		return "Weapon 2"
	elseif item.type == "Flask" and item.base.subType == "Mana" and data.itemMods.Runes then
		return "Flask 2"
	elseif item.type == "Charm" then
		return "Charm 1"
	elseif item.type == "Jewel" then
		return "Jewel 1"
	end
	return item:GetPrimarySlot()
end

local function gates_of(item)
	local lines = {}
	for _, field in ipairs({ "implicitModLines", "explicitModLines" }) do
		for _, mod_line in ipairs(item[field]) do
			lines[#lines + 1] = itemLib.applyRange(mod_line.line, 1)
		end
	end
	return mod_lines.gates(lines)
end

local function describe(id, item)
	local weapon = item.base.weapon and data.weaponTypeInfo[item.base.type]
	local subtype = item.base.subType
	return {
		id = id,
		raw = item:BuildRaw(),
		slot = slot_of(item),
		weapon = weapon and item.base.type or nil,
		two_handed = weapon and not weapon.oneHand or false,
		quiver = item.type == "Quiver",
		cluster = item.clusterJewel ~= nil or subtype == "Blightcore",
	}
end

local function sorted_names(tbl)
	local names = {}
	for name in pairs(tbl) do
		names[#names + 1] = name
	end
	table.sort(names)
	return names
end

--- Adds a suffix to the IDs that are not unique.
local function make_unique(list, suffix)
	local count = {}
	for _, entry in ipairs(list) do
		count[entry.id] = (count[entry.id] or 0) + 1
	end
	for _, entry in ipairs(list) do
		if count[entry.id] > 1 then
			entry.id = entry.id .. ", " .. suffix(entry)
		end
	end
	return list
end

--- Returns every unique. Upstream skips a unique whose base is not in its data.
function items.uniques()
	local list = {}
	for _, group in ipairs(sorted_names(data.uniques)) do
		for index, raw in pairs(data.uniques[group]) do
			local item = parse(raw, "UNIQUE")
			if item.base then
				local entry = describe(item.title, item)
				entry.base_name = item.baseName
				entry.gates = gates_of(item)
				entry.index = group .. " " .. tostring(index)
				list[#list + 1] = entry
			end
		end
	end
	make_unique(list, function(entry)
		return entry.base_name
	end)
	make_unique(list, function(entry)
		return entry.index
	end)
	table.sort(list, function(a, b)
		return a.id < b.id
	end)
	return list
end

--- Item text of a base. PoE 2 keys its bases by ID, and some share a name.
local function base_text(key)
	local base = data.itemBases[key]
	local lines = { "Rarity: NORMAL", base.name or key }
	if base.id then
		lines[#lines + 1] = "Base Type Id: " .. base.id
	end
	local implicits = {}
	for line in (base.implicit or ""):gmatch("[^\n]+") do
		implicits[#implicits + 1] = line
	end
	lines[#lines + 1] = "Implicits: " .. #implicits
	for _, line in ipairs(implicits) do
		lines[#lines + 1] = line
	end
	return table.concat(lines, "\n")
end

--- Returns every item base.
function items.bases()
	local list = {}
	for _, key in ipairs(sorted_names(data.itemBases)) do
		local item = parse(base_text(key))
		assert(item.base == data.itemBases[key], "the item has another base: " .. key)
		local entry = describe(item.baseName, item)
		entry.key = key:match("[^/]+$")
		list[#list + 1] = entry
	end
	return make_unique(list, function(entry)
		return entry.key
	end)
end

--- Returns the first base for each slot type of `Data/ModRunes.lua`.
local function rune_bases()
	local bases = {}
	for _, key in ipairs(sorted_names(data.itemBases)) do
		local base = data.itemBases[key]
		if base.socketLimit and not base.hidden then
			for _, slot_type in pairs({ parse(base_text(key)):GetSocketedAugmentTypes() }) do
				bases[slot_type] = bases[slot_type] or key
			end
		end
	end
	return bases
end

--- Returns every rune in an item of each type that it fits. A rune without `raw` fits no item.
function items.runes()
	local list = {}
	local runes = data.itemMods.Runes
	if not runes then
		return list
	end
	local bases = rune_bases()
	for _, rune in ipairs(sorted_names(runes)) do
		for _, slot_type in ipairs(sorted_names(runes[rune])) do
			local id = rune .. " in " .. slot_type
			if bases[slot_type] then
				local item = parse(base_text(bases[slot_type]))
				item.itemSocketCount = math.max(item.itemSocketCount or 0, 1)
				item.runes = { rune }
				item.sockets = { { group = 0 } }
				item:UpdateRunes()
				list[#list + 1] = describe(id, item)
			else
				list[#list + 1] = { id = id }
			end
		end
	end
	return list
end

return items
