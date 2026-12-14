-- Exports PoE 1 enchantments (`Data/Enchantment*.lua`) by skill and by source, matching upstream
-- `Modules/Data.lua` (`data.enchantmentSource` and `data.enchantments`).
-- Returns a function `(src, codec, array) -> enchantments_json`.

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

local function sorted_keys(tbl)
	local keys = {}
	for key in pairs(tbl) do
		keys[#keys + 1] = key
	end
	table.sort(keys)
	return keys
end

local function encode_source_map(tbl, codec, array)
	local parts = {}
	for _, source_id in ipairs(sorted_keys(tbl)) do
		parts[#parts + 1] = codec.str(source_id) .. ":" .. array(tbl[source_id], codec.str)
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local function load(src, file)
	return dofile(src .. "/Data/" .. file .. ".lua")
end

-- Mirrors `Modules/Data.lua`: weapon enchantments can be plain lines or tables keyed by weapon type.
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

return function(src, codec, array)
	local str = codec.str
	local sources_json = array(ENCHANTMENT_SOURCES, function(source)
		return "{" .. str("id") .. ":" .. str(source.id) .. "," .. str("label") .. ":" .. str(source.label) .. "}"
	end)

	local helmet_tbl = load(src, "EnchantmentHelmet")
	local helmet_parts = {}
	for _, skill in ipairs(sorted_keys(helmet_tbl)) do
		helmet_parts[#helmet_parts + 1] = str(skill) .. ":" .. encode_source_map(helmet_tbl[skill], codec, array)
	end
	local helmet_json = "{\n" .. table.concat(helmet_parts, ",\n") .. "\n}"

	local by_type = {}
	for _, spec in ipairs(TYPE_FILES) do
		by_type[spec.item_type] = load(src, spec.file)
	end
	local weapon_tbl = load(src, "EnchantmentWeapon")
	for _, base_type in ipairs(WEAPON_TYPES) do
		by_type[base_type] = weapon_enchantments(weapon_tbl, base_type)
	end
	local type_parts = {}
	for _, item_type in ipairs(sorted_keys(by_type)) do
		type_parts[#type_parts + 1] = str(item_type) .. ":" .. encode_source_map(by_type[item_type], codec, array)
	end
	local by_type_json = "{\n" .. table.concat(type_parts, ",\n") .. "\n}"

	return "{"
		.. str("sources") .. ":" .. sources_json .. ",\n"
		.. str("helmet") .. ":" .. helmet_json .. ",\n"
		.. str("by_type") .. ":" .. by_type_json
		.. "\n}"
end
