-- Projects the pinned Lua modifier pools onto the fields used by the game-data export.
local game = assert(os.getenv("POB_GAME"), "set POB_GAME")
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_path = assert(os.getenv("MODS_OUT"), "set MODS_OUT")
local json = require("dkjson")
local pool_names = {
	poe1 = {
		"BeastCraft", "ModCorrupted", "ModDelve", "ModEldritch", "ModExplicit", "ModFlask",
		"ModFoulborn", "ModGraft", "ModItemExclusive", "ModJewel", "ModJewelAbyss",
		"ModJewelCharm", "ModJewelCluster", "ModMercenary", "ModNecropolis", "ModScourge",
		"ModSynthesis", "ModTincture", "ModVeiled", "Uniques/Special/BoundByDestiny",
		"Uniques/Special/WatchersEye",
	},
	poe2 = {
		"ModAssassinCoin", "ModBloodmarked", "ModCharm", "ModCorrupted", "ModFlask", "ModIncursionLimb",
		"ModItem", "ModItemExclusive", "ModJewel", "ModVeiled",
	},
}

local function project(mod)
	local lines = {}
	for i, line in ipairs(mod) do
		lines[i] = line
	end
	return {
		lines = lines, type = mod.type or json.null, affix = mod.affix, statOrder = mod.statOrder,
		level = mod.level, group = mod.group, families = mod.families or {},
		weightKey = mod.weightKey or {}, weightVal = mod.weightVal or {},
		weightMultiplierKey = mod.weightMultiplierKey or {}, weightMultiplierVal = mod.weightMultiplierVal or {},
		tags = mod.tags or {}, modTags = mod.modTags or {},
		unscalable = mod.unscalable or false, nodeType = mod.nodeType or json.null,
	}
end

local reference = { pools = {}, scalability = {} }
for _, name in ipairs(assert(pool_names[game], "unknown game " .. game)) do
	local pool = setmetatable({}, { __jsontype = "object" })
	for id, mod in pairs(dofile(src .. "/Data/" .. name .. ".lua")) do
		pool[id] = project(mod)
	end
	reference.pools[name] = pool
end
for line, rules in pairs(dofile(src .. "/Data/ModScalability.lua")) do
	local values = {}
	for i, rule in ipairs(rules) do
		values[i] = { scalable = rule.isScalable or false, formats = rule.formats or {} }
	end
	reference.scalability[line] = values
end

local out = assert(io.open(out_path, "w"))
assert(out:write(json.encode(reference)))
assert(out:close())
