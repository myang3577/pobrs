-- Modifier lists of the crafting sources that upstream offers besides the item affix pools:
-- essences, corruption, Scourge, eldritch implicits, veiled, delve, fossil, and incursion modifiers,
-- and the PoE 2 equivalents. Returns a function `(game, load_mods) -> list` of
-- `{ source = string, id = string, mod = table }` entries. Each `mod` has the fields of an
-- upstream item modifier.

-- Modifiers that only the Well of Souls reveals.
local DESECRATED_TAGS = { ulaman_mod = true, amanamu_mod = true, kurgal_mod = true, unveiled_mod = true }

local JEWEL_COLORS = { "Ruby", "Emerald", "Sapphire", "Diamond" }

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

local function load_json(path)
	local file = assert(io.open(path))
	local raw = file:read("*a")
	file:close()
	local decoded, _, err = require("dkjson").decode(raw)
	assert(decoded, err)
	return decoded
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

local function poe1_sources(load_mods)
	local list = {}
	local explicit = load_mods("ModExplicit")
	local function same(mod)
		return mod
	end
	add_all(list, "corrupted", load_mods("ModCorrupted"), same)
	add_glimpse_of_chaos(list, load_mods("ModItemExclusive"), function(_, id)
		return id:find("^UniqueSpecialCorruption")
	end)
	add_all(list, "scourge", load_mods("ModScourge"), same)
	add_all(list, "eldritch", load_mods("ModEldritch"), function(mod)
		-- The variants for a Unique Enemy or a Pinnacle Boss belong to the group of the modifier.
		return with(mod, { group = mod.group:gsub("PinnaclePresence", ""):gsub("UniquePresence", "") })
	end)
	add_essences(list, load_json(assert(os.getenv("ESSENCES_IN"), "set ESSENCES_IN")), function(id)
		return explicit[id]
	end)
	add_all(list, "veiled", load_mods("ModVeiled"), same)
	add_all(list, "beastcraft", load_mods("BeastCraft"), function(mod)
		return with(mod, { weightKey = {}, weightVal = {} })
	end)
	-- `pob-data-gen prepare-drop-only-mods` writes them from `data-src/poe1/drop_only.toml`.
	local drop_only = load_json(assert(os.getenv("DROP_ONLY_IN"), "set DROP_ONLY_IN"))
	local delve = load_mods("ModDelve")
	add_drop_only(list, "delve", drop_only.delve, delve)
	-- `ItemClass:CheckIfModIsDelve`: the fossil modifiers.
	add_all(list, "fossil", delve, function(mod)
		return (mod.affix == "Subterranean" or mod.affix == "of the Underground") and mod or nil
	end)
	add_drop_only(list, "incursion", drop_only.incursion, explicit)
	add_all(list, "necropolis", load_mods("ModNecropolis"), function(mod)
		local keys = {}
		for i, key in ipairs(mod.weightKey) do
			keys[i] = key:gsub("necropolis_", "")
		end
		return with(mod, { weightKey = keys })
	end)
	add_all(list, "synthesis", load_mods("ModSynthesis"), function(mod)
		return with(mod, { weightKey = {}, weightVal = {} })
	end)
	return list
end

-- The emotions that give one jewel modifier, as one entry for each emotion and modifier.
local function add_emotions(list, emotions, jewel_mods)
	for _, key in ipairs(sorted_keys(emotions)) do
		local emotion = emotions[key]
		for _, color in ipairs(JEWEL_COLORS) do
			local base = emotion.radiusJewel and ("Time-Lost " .. color) or color
			for _, affix_type in ipairs(sorted_keys(emotion.mods[color] or {})) do
				local mod_id = emotion.mods[color][affix_type]
				local mod = jewel_mods[mod_id]
				if mod then
					list[#list + 1] = {
						source = "emotion",
						id = table.concat({ key:match("([^/]+)$"), color, mod_id }, ":"),
						key = mod_id,
						mod = restricted(mod, { base }, { affix = emotion.name }),
					}
				end
			end
		end
	end
end

local function poe2_sources(load_mods)
	local list = {}
	local item, exclusive = load_mods("ModItem"), load_mods("ModItemExclusive")
	local corrupted = load_mods("ModCorrupted")
	add_all(list, "corrupted", corrupted, function(mod)
		return mod.type == "Corrupted" and mod or nil
	end)
	add_glimpse_of_chaos(list, corrupted, function(mod)
		return mod.type == "SpecialCorrupted"
	end)
	add_essences(list, load_json(assert(os.getenv("ESSENCES_IN"), "set ESSENCES_IN")), function(id)
		return item[id] or exclusive[id]
	end)
	add_all(list, "desecrated", load_mods("ModVeiled"), function(mod)
		for _, tag in ipairs(mod.modTags or {}) do
			if DESECRATED_TAGS[tag] and mod.type then
				return mod
			end
		end
	end)
	add_emotions(
		list,
		load_json(assert(os.getenv("LIQUID_EMOTIONS_IN"), "set LIQUID_EMOTIONS_IN")),
		load_mods("ModJewel")
	)
	return list
end

return function(game, load_mods)
	return game == "poe1" and poe1_sources(load_mods) or poe2_sources(load_mods)
end
