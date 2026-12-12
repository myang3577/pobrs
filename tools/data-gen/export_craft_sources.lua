-- Modifier lists of the crafting sources that upstream offers besides the item affix pools:
-- essences, corruption, Scourge, eldritch implicits, veiled, delve, fossil, and incursion modifiers,
-- enchantments, and the PoE 2 equivalents. Returns a function `(game, src) -> list` of
-- `{ source = string, id = string, mod = table }` entries. Each `mod` has the fields of an
-- upstream item modifier.

local WEAPON_TYPES = {
	"Bow", "Claw", "Dagger", "Staff", "Wand", "One Handed Axe", "One Handed Mace", "One Handed Sword",
	"Sceptre", "Thrusting One Handed Sword", "Fishing Rod", "Two Handed Axe", "Two Handed Mace",
	"Two Handed Sword",
}

local ENCHANTMENT_FILES = {
	{ file = "EnchantmentHelmet", types = { "Helmet" } },
	{ file = "EnchantmentBoots", types = { "Boots" } },
	{ file = "EnchantmentGloves", types = { "Gloves" } },
	{ file = "EnchantmentBelt", types = { "Belt" } },
	{ file = "EnchantmentBody", types = { "Body Armour" } },
	{ file = "EnchantmentWeapon", types = WEAPON_TYPES },
	{ file = "EnchantmentFlask", types = { "Flask" } },
}

local ENCHANTMENT_LABELS = {
	ENKINDLING = "Enkindling Orb",
	INSTILLING = "Instilling Orb",
	RUNESMITH = "Runecraft Bench",
	HEIST = "Heist",
	HARVEST = "Harvest",
	DEDICATION = "Dedication to the Goddess",
	ENDGAME = "Eternal Labyrinth",
	MERCILESS = "Merciless Labyrinth",
	CRUEL = "Cruel Labyrinth",
	NORMAL = "Normal Labyrinth",
}

-- Modifiers that only the Well of Souls reveals.
local DESECRATED_TAGS = { ulaman_mod = true, amanamu_mod = true, kurgal_mod = true, unveiled_mod = true }

local JEWEL_COLOURS = { "Ruby", "Emerald", "Sapphire", "Diamond" }

local function sorted_keys(tbl)
	local keys = {}
	for key in pairs(tbl) do
		keys[#keys + 1] = key
	end
	table.sort(keys)
	return keys
end

-- A copy of `mod` with the fields of `changes`.
local function with(mod, changes)
	local copy = {}
	for key, value in pairs(mod) do
		copy[key] = value
	end
	for key, value in pairs(changes) do
		copy[key] = value
	end
	return copy
end

-- A modifier that only the given item types allow.
local function restricted(mod, types, changes)
	local set = {}
	for _, name in ipairs(types) do
		set[name] = true
	end
	return with(with(mod, { types = set, weightKey = {}, weightVal = {} }), changes or {})
end

local function load(src, file)
	return dofile(src .. "/Data/" .. file .. ".lua")
end

local function add_all(list, source, tbl, change)
	for _, id in ipairs(sorted_keys(tbl)) do
		local mod = change(tbl[id], id)
		if mod then
			list[#list + 1] = { source = source, id = id, mod = mod }
		end
	end
end

-- One entry for each essence and modifier, with the item types that get this modifier.
local function add_essences(list, essences, find_mod)
	for _, key in ipairs(sorted_keys(essences)) do
		local essence = essences[key]
		local types_of = {}
		for item_type, mod_id in pairs(essence.mods) do
			types_of[mod_id] = types_of[mod_id] or {}
			table.insert(types_of[mod_id], item_type)
		end
		for _, mod_id in ipairs(sorted_keys(types_of)) do
			-- Essence mods that grant a passive have no text.
			local mod = find_mod(mod_id)
			if mod then
				list[#list + 1] = {
					source = "essence",
					id = key:match("([^/]+)$") .. ":" .. mod_id,
					mod = restricted(mod, types_of[mod_id], { affix = essence.name, type = mod.type or "Suffix" }),
				}
			end
		end
	end
end

local function add_enchantment(list, spec, skill, tier, entry, index)
	local text = type(entry) == "table" and table.concat(entry, "/") or entry
	local types = spec.types
	if type(entry) == "table" then
		types = sorted_keys(entry.types)
	end
	local mod = { type = "Enchant", affix = skill and (skill .. ", " .. ENCHANTMENT_LABELS[tier]) or ENCHANTMENT_LABELS[tier] }
	for line in text:gmatch("[^/]+") do
		mod[#mod + 1] = line
	end
	-- The strengths of one enchantment share a group.
	mod.group = skill or text:gsub("%d+%.?%d*", "#")
	list[#list + 1] = {
		source = "enchantment",
		id = table.concat({ spec.file, skill or "", tier, index }, ":"),
		mod = restricted(mod, types),
	}
end

local function add_enchantments(list, src)
	for _, spec in ipairs(ENCHANTMENT_FILES) do
		local tbl = load(src, spec.file)
		local function add_tiers(skill, tiers)
			for _, tier in ipairs(sorted_keys(tiers)) do
				for index, entry in ipairs(tiers[tier]) do
					add_enchantment(list, spec, skill, tier, entry, index)
				end
			end
		end
		if ENCHANTMENT_LABELS[next(tbl)] then
			add_tiers(nil, tbl)
		else
			for _, skill in ipairs(sorted_keys(tbl)) do
				add_tiers(skill, tbl[skill])
			end
		end
	end
end

-- The corruption modifiers of the unique helmet Glimpse of Chaos, which upstream offers for all
-- helmets.
local function add_glimpse_of_chaos(list, mods, is_special)
	add_all(list, "glimpse_of_chaos", mods, function(mod, id)
		return is_special(mod, id) and restricted(mod, { "Helmet" }, { type = "Corrupted" }) or nil
	end)
end

local function add_drop_only(list, source, categories, mods)
	add_all(list, source, categories, function(entry, id)
		return restricted(assert(mods[id], "unknown modifier " .. id), entry.categories)
	end)
end

local function poe1_sources(src)
	local list = {}
	local explicit = load(src, "ModExplicit")
	local function same(mod)
		return mod
	end
	add_all(list, "corrupted", load(src, "ModCorrupted"), same)
	add_glimpse_of_chaos(list, load(src, "ModItemExclusive"), function(_, id)
		return id:find("^UniqueSpecialCorruption")
	end)
	add_all(list, "scourge", load(src, "ModScourge"), same)
	add_all(list, "eldritch", load(src, "ModEldritch"), function(mod)
		-- The variants for a Unique Enemy or a Pinnacle Boss belong to the group of the modifier.
		return with(mod, { group = mod.group:gsub("PinnaclePresence", ""):gsub("UniquePresence", "") })
	end)
	add_essences(list, load(src, "Essence"), function(id)
		return explicit[id]
	end)
	add_all(list, "veiled", load(src, "ModVeiled"), same)
	add_all(list, "beastcraft", load(src, "BeastCraft"), function(mod)
		return with(mod, { weightKey = {}, weightVal = {} })
	end)
	local delve = load(src, "ModDelve")
	add_drop_only(list, "delve", load(src, "DelveDropOnly"), delve)
	-- `ItemClass:CheckIfModIsDelve`: the fossil modifiers.
	add_all(list, "fossil", delve, function(mod)
		return (mod.affix == "Subterranean" or mod.affix == "of the Underground") and mod or nil
	end)
	add_drop_only(list, "incursion", load(src, "IncursionDropOnly"), explicit)
	add_all(list, "necropolis", load(src, "ModNecropolis"), function(mod)
		local keys = {}
		for i, key in ipairs(mod.weightKey) do
			keys[i] = key:gsub("necropolis_", "")
		end
		return with(mod, { weightKey = keys })
	end)
	add_all(list, "synthesis", load(src, "ModSynthesis"), function(mod)
		return with(mod, { weightKey = {}, weightVal = {} })
	end)
	add_enchantments(list, src)
	return list
end

-- The emotions that give one jewel modifier, as one entry for each emotion and modifier.
local function add_emotions(list, emotions, jewel_mods)
	for _, key in ipairs(sorted_keys(emotions)) do
		local emotion = emotions[key]
		for _, colour in ipairs(JEWEL_COLOURS) do
			local base = emotion.radiusJewel and ("Time-Lost " .. colour) or colour
			for _, affix_type in ipairs(sorted_keys(emotion.mods[colour] or {})) do
				local mod_id = emotion.mods[colour][affix_type]
				local mod = jewel_mods[mod_id]
				if mod then
					list[#list + 1] = {
						source = "emotion",
						id = table.concat({ key:match("([^/]+)$"), colour, mod_id }, ":"),
						key = mod_id,
						mod = restricted(mod, { base }, { affix = emotion.name }),
					}
				end
			end
		end
	end
end

local function poe2_sources(src)
	local list = {}
	local item, exclusive = load(src, "ModItem"), load(src, "ModItemExclusive")
	local corrupted = load(src, "ModCorrupted")
	add_all(list, "corrupted", corrupted, function(mod)
		return mod.type == "Corrupted" and mod or nil
	end)
	add_glimpse_of_chaos(list, corrupted, function(mod)
		return mod.type == "SpecialCorrupted"
	end)
	add_essences(list, load(src, "Essence"), function(id)
		return item[id] or exclusive[id]
	end)
	add_all(list, "desecrated", load(src, "ModVeiled"), function(mod)
		for _, tag in ipairs(mod.modTags or {}) do
			if DESECRATED_TAGS[tag] and mod.type then
				return mod
			end
		end
	end)
	add_emotions(list, load(src, "LiquidEmotions"), load(src, "ModJewel"))
	return list
end

return function(game, src)
	return game == "poe1" and poe1_sources(src) or poe2_sources(src)
end
