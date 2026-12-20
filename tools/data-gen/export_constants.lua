-- Exports a normalized constants JSON file from an upstream PoB `Data/Misc.lua`, or its table
-- extracted from the game files. `pob-data-gen merge-skill-stat-map` and `merge-rule-constants`
-- then add the hand-written skill stat map and constants of `data-src/<game>/`.
-- Run inside the pobrs-lua-parity Docker image (see export_constants.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src CONSTANTS_OUT=/out/constants-poe1.json \
--     luajit /tools/export_constants.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("CONSTANTS_OUT"), "CONSTANTS_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str, num, sorted_string_keys, is_array = codec.str, codec.num, codec.sorted_string_keys, codec.is_array

-- Boolean constants, such as `enable_weapon_sets`, export as 1 or 0.
local function number_map(tbl)
	local parts = {}
	for _, key in ipairs(sorted_string_keys(tbl)) do
		local value = tbl[key]
		if type(value) == "boolean" then
			value = value and 1 or 0
		end
		parts[#parts + 1] = str(key) .. ":" .. num(value)
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Per-level tables: dense numeric arrays named `*Table` or `*Table<n>`, such as `monsterLifeTable2`.
local function monster_tables(misc)
	local tables = {}
	for key, value in pairs(misc) do
		if type(key) == "string" and key:match("Table%d*$") and type(value) == "table" then
			assert(#value > 0 and is_array(value), key .. " is not a dense array")
			local parts = {}
			for i, item in ipairs(value) do
				parts[i] = num(item)
			end
			tables[key] = "[" .. table.concat(parts, ",") .. "]"
		end
	end
	local parts = {}
	for _, key in ipairs(sorted_string_keys(tables)) do
		parts[#parts + 1] = str(key) .. ":" .. tables[key]
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Upstream `data.goldRespecPrices`: the gold that one passive point refund costs, by character
-- level.
local function gold_respec_prices(misc)
	local prices = misc.goldRespecPrices
	assert(type(prices) == "table" and #prices > 0 and is_array(prices), "missing goldRespecPrices")
	local parts = {}
	for i, price in ipairs(prices) do
		parts[i] = num(price)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

local misc = dofile(script_dir .. "/load_data_file.lua")(src, "misc")
local fields = {
	'"game":' .. str(game),
	'"upstream_commit":' .. str(upstream_commit),
	'"character_constants":' .. number_map(misc.characterConstants),
	'"game_constants":' .. number_map(misc.gameConstants),
	'"monster_constants":' .. number_map(misc.monsterConstants),
	'"monster_tables":' .. monster_tables(misc),
	'"gold_respec_prices":' .. gold_respec_prices(misc),
}
if game == "poe2" then
	local bonus = misc.inevitableCritDamageBonusPerReroll
	assert(type(bonus) == "number", "missing inevitableCritDamageBonusPerReroll")
	fields[#fields + 1] = '"inevitable_crit_damage_bonus_per_reroll":' .. num(bonus)
end
local out = assert(io.open(out_path, "w"))
out:write("{", table.concat(fields, ","), "}\n")
out:close()
