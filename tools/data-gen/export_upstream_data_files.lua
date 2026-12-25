-- Writes the upstream `Data/*.lua` tables that `pob-data-gen` extracts from the game files as
-- `<DATA_FILES_OUT>/<table>.json`, with the values that the exports read, for data parity. The
-- runes (`Data/ModRunes.lua`) are read by `pob-data-gen` itself. The pantheons have the shape of
-- the game data bundle.
local game = assert(os.getenv("POB_GAME"), "set POB_GAME")
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_dir = assert(os.getenv("DATA_FILES_OUT"), "set DATA_FILES_OUT")
local json = require("dkjson")

local function object(tbl)
	return setmetatable(tbl or {}, { __jsontype = "object" })
end

local function data(name)
	return dofile(src .. "/Data/" .. name .. ".lua")
end

-- The keys of `Data/Misc.lua` that the constants export and the jewel radii read.
local function misc()
	local misc = data("Misc")
	local out = {
		characterConstants = object(misc.characterConstants),
		monsterConstants = object(misc.monsterConstants),
		gameConstants = object(misc.gameConstants),
		goldRespecPrices = misc.goldRespecPrices,
		playerMinionIntrinsicStats = misc.playerMinionIntrinsicStats and object(misc.playerMinionIntrinsicStats),
		hollowPalmAddedPhys = misc.hollowPalmAddedPhys,
		inevitableCritDamageBonusPerReroll = misc.inevitableCritDamageBonusPerReroll,
	}
	for key, value in pairs(misc) do
		if type(key) == "string" and key:match("Table%d*$") and type(value) == "table" then
			out[key] = value
		end
	end
	-- Only the PoE 1 engine reads the monster multipliers by map level.
	if game == "poe1" then
		out.mapLevelLifeMult = object(misc.mapLevelLifeMult)
		out.mapLevelBossLifeMult = object(misc.mapLevelBossLifeMult)
		out.mapLevelBossAilmentMult = object(misc.mapLevelBossAilmentMult)
	elseif game == "poe2" then
		local totems = object()
		for id, mult in pairs(misc.totemLifeMult or {}) do
			totems[tostring(id)] = mult
		end
		out.totemLifeMult = totems
	end
	return out
end

local function nested(name)
	return function()
		local tbl = object(data(name))
		for key, inner in pairs(tbl) do
			tbl[key] = object(inner)
		end
		return tbl
	end
end

local function master_mods()
	local mods = {}
	for i, mod in ipairs(data("ModMaster")) do
		local lines = {}
		for j, line in ipairs(mod) do
			lines[j] = line
		end
		mods[i] = {
			type = mod.type, affix = mod.affix, modTags = mod.modTags, lines = lines,
			statOrder = mod.statOrder, level = mod.level, group = mod.group, types = object(mod.types),
		}
	end
	return mods
end

local function array(tbl)
	local out = setmetatable({}, { __jsontype = "array" })
	for i, value in ipairs(tbl) do
		out[i] = value
	end
	return out
end

local function charm_empowerments()
	local out = object()
	for name, lines in pairs(data("CharmEmpowerments")) do
		out[name] = array(lines)
	end
	return out
end

-- `Data/Affinities.lua` keeps the tag beside the bonus lines.
local function affinities()
	local out = object()
	for name, affinity in pairs(data("Affinities")) do
		out[name] = { tag = affinity.tag, lines = array(affinity) }
	end
	return out
end

-- dkjson writes a sequence as an array, so the stat values become string keys.
local function stat_lookups()
	local out = object()
	for func, names in pairs(data("StatLookups")) do
		local by_value = object()
		for value, name in pairs(names) do
			by_value[tostring(value)] = name
		end
		out[func] = by_value
	end
	return out
end

-- The modifier lines of each soul. The bundle does not keep the stat values of the lines.
local function pantheons()
	local out = {}
	for id, god in pairs(data("Pantheons")) do
		local souls = {}
		for i, soul in ipairs(god.souls) do
			local lines = {}
			for j, mod in ipairs(soul.mods) do
				lines[j] = mod.line
			end
			souls[i] = { name = soul.name, lines = array(lines) }
		end
		table.insert(out, { id = id, major = god.isMajorGod, souls = array(souls) })
	end
	return array(out)
end

local TABLES = {
	poe1 = {
		misc = misc,
		currency_names = function() return object(data("CurrencyNames")) end,
		master_mods = master_mods,
		viscera = function() return data("Viscera") end,
		pantheons = pantheons,
	},
	poe2 = {
		misc = misc,
		currency_names = function() return object(data("CurrencyNames")) end,
		character_melee_skills = nested("CharacterMeleeSkills"),
		character_skill_display_mods = nested("CharacterSkillDisplayMods"),
		charm_empowerments = charm_empowerments,
		affinities = affinities,
		stat_lookups = stat_lookups,
	},
}

for name, read in pairs(assert(TABLES[game], "unknown game " .. game)) do
	local out = assert(io.open(out_dir .. "/" .. name .. ".json", "w"))
	assert(out:write(json.encode(read())))
	assert(out:close())
end
