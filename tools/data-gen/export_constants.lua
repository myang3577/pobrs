-- Exports a normalized constants JSON file from an upstream PoB `Data/Misc.lua` and
-- `Data/SkillStatMap.lua`.
-- Run inside the pobrs-lua-parity Docker image (see export_constants.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src CONSTANTS_OUT=/out/constants-poe1.json \
--     luajit /tools/export_constants.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("CONSTANTS_OUT"), "CONSTANTS_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

-- Global.lua defines the numeric `SkillType`, `ModFlag`, and `KeywordFlag` tables that the stat map
-- uses. It only calls `copyTable` at load time.
function copyTable(tbl)
	local copy = {}
	for key, value in pairs(tbl) do
		copy[key] = value
	end
	return copy
end
dofile(src .. "/Data/Global.lua")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str, num, sorted_string_keys, is_array = codec.str, codec.num, codec.sorted_string_keys, codec.is_array
codec.skill_type_names = codec.build_skill_type_names(SkillType)

local function count_keys(tbl)
	local count = 0
	for _ in pairs(tbl) do
		count = count + 1
	end
	return count
end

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

-- `data.misc` and `data.highPrecisionMods` are table literals in Modules/Data.lua. That module
-- needs the whole PoB runtime, so evaluate only the literal text. `data.misc` reads constants from
-- `Data/Misc.lua`, so those are the `data` of the chunk.
local function data_literal(source, name, env)
	local start = source:find("\n" .. name .. " = {", 1, true)
	assert(start, "missing " .. name .. " in Modules/Data.lua")
	local body_start = source:find("{", start, true)
	local body_end = source:find("\n}\n", body_start, true)
	assert(body_end, "unterminated " .. name)
	local chunk = assert(load("return " .. source:sub(body_start, body_end + 2), "=" .. name, "t", env))
	return chunk()
end

-- Numeric entries only. Upstream also keeps booleans or tables here, which calcs do not read.
local function misc_numbers(tbl)
	local numbers = {}
	for key, value in pairs(tbl) do
		if type(value) == "number" then
			numbers[key] = value
		end
	end
	return numbers
end

-- `{ [name] = { [mod_type] = precision } }` becomes a sorted flat list.
local function high_precision_mods(tbl)
	local parts = {}
	for _, name in ipairs(sorted_string_keys(tbl)) do
		for _, mod_type in ipairs(sorted_string_keys(tbl[name])) do
			parts[#parts + 1] = string.format(
				'{"name":%s,"mod_type":%s,"precision":%s}',
				str(name),
				str(mod_type),
				num(tbl[name][mod_type])
			)
		end
	end
	return "[" .. table.concat(parts, ",") .. "]", #parts
end

local misc = dofile(src .. "/Data/Misc.lua")
local data_file = assert(io.open(src .. "/Modules/Data.lua", "rb"))
local data_source = data_file:read("*a")
data_file:close()
local misc_constants = misc_numbers(data_literal(data_source, "data.misc", { data = misc }))
local precision_json, precision_count =
	high_precision_mods(data_literal(data_source, "data.highPrecisionMods", {}))
local stat_map_source = assert(loadfile(src .. "/Data/SkillStatMap.lua"))
local stat_map_json, stat_count =
	codec.encode_stat_map(stat_map_source()(codec.make_mod, codec.make_flag, codec.make_skill_data))

local fields = {
	'"game":' .. str(game),
	'"upstream_commit":' .. str(upstream_commit),
	'"character_constants":' .. number_map(misc.characterConstants),
	'"game_constants":' .. number_map(misc.gameConstants),
	'"monster_constants":' .. number_map(misc.monsterConstants),
	'"monster_tables":' .. monster_tables(misc),
	'"gold_respec_prices":' .. gold_respec_prices(misc),
	'"skill_stat_map":' .. stat_map_json,
	'"misc_constants":' .. number_map(misc_constants),
	'"high_precision_mods":' .. precision_json,
}
-- Upstream `data.inevitableCritDamageBonusPerReroll` (PoE 2 only): the change in percent of the
-- Critical Damage Bonus of Inevitable Critical Hits per failed roll.
if misc.inevitableCritDamageBonusPerReroll then
	fields[#fields + 1] = '"inevitable_crit_damage_bonus_per_reroll":' .. num(misc.inevitableCritDamageBonusPerReroll)
end
local out = assert(io.open(out_path, "w"))
out:write("{", table.concat(fields, ","), "}\n")
out:close()
io.stderr:write(string.format(
	"exported %d skill stats, %d misc constants, %d high precision mods (%d misplaced tags moved, "
		.. "%d non-tag values dropped)\n",
	stat_count,
	count_keys(misc_constants),
	precision_count,
	codec.normalized_count,
	codec.dropped_count
))
