-- Exports the trade search data of upstream as JSON: the trade stats of each mod with their value
-- ranges per item category (`Data/QueryMods.lua`), the pseudo stats of the trade site
-- (`Data/TradeSiteStats.lua`), and the names of the currency base items
-- (`Data/CurrencyNames.lua`, or its table extracted from the game files).
-- Run inside the pobrs-lua-parity Docker image (see export_trade.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src TRADE_OUT=/out/trade-poe1.json \
--     luajit /tools/export_trade.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("TRADE_OUT"), "TRADE_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str, num, sorted_string_keys = codec.str, codec.num, codec.sorted_string_keys

local function opt_str(value)
	return value ~= nil and str(value) or nil
end

local function obj(fields)
	local parts = {}
	for _, field in ipairs(fields) do
		if field[2] ~= nil then
			parts[#parts + 1] = str(field[1]) .. ":" .. field[2]
		end
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Fields of a QueryMods entry that are not the value range of an item category.
local ENTRY_FIELDS = {
	tradeMod = true,
	specialCaseData = true,
	sign = true,
	inverseKey = true,
	invertOnNegative = true,
	usePositiveSign = true,
}
local SPECIAL_CASE_FIELDS = {
	overrideModLine = true,
	overrideModLineSingular = true,
	overrideModLinePlural = true,
}
local TRADE_MOD_FIELDS = { id = true, text = true, type = true }

local function check_fields(tbl, known, what)
	for key in pairs(tbl) do
		assert(known[key], "unknown field " .. tostring(key) .. " of " .. what)
	end
end

local function query_mod(key, entry)
	check_fields(entry.tradeMod, TRADE_MOD_FIELDS, "tradeMod " .. key)
	check_fields(entry.specialCaseData, SPECIAL_CASE_FIELDS, "specialCaseData " .. key)
	local ranges = {}
	for _, category in ipairs(sorted_string_keys(entry)) do
		if not ENTRY_FIELDS[category] then
			local range = entry[category]
			assert(type(range) == "table" and range.min and range.max, "bad range " .. category .. " of " .. key)
			ranges[#ranges + 1] = str(category) .. ":[" .. num(range.min) .. "," .. num(range.max) .. "]"
		end
	end
	local special = entry.specialCaseData
	return obj({
		{ "trade_id", str(entry.tradeMod.id) },
		{ "text", str(entry.tradeMod.text) },
		{ "sign", opt_str(entry.sign ~= "" and entry.sign or nil) },
		{ "inverse_key", opt_str(entry.inverseKey) },
		{ "invert_on_negative", entry.invertOnNegative and "true" or nil },
		{ "use_positive_sign", entry.usePositiveSign and "true" or nil },
		{ "override_line", opt_str(special.overrideModLine) },
		{ "override_singular", opt_str(special.overrideModLineSingular) },
		{ "override_plural", opt_str(special.overrideModLinePlural) },
		{ "ranges", "{" .. table.concat(ranges, ",") .. "}" },
	})
end

local function query_mods()
	local mods = dofile(src .. "/Data/QueryMods.lua")
	local groups = {}
	for _, mod_type in ipairs(sorted_string_keys(mods)) do
		local entries = {}
		for _, key in ipairs(sorted_string_keys(mods[mod_type])) do
			entries[#entries + 1] = str(key) .. ":" .. query_mod(key, mods[mod_type][key])
		end
		groups[#groups + 1] = str(mod_type) .. ":{" .. table.concat(entries, ",") .. "}"
	end
	return "{" .. table.concat(groups, ",") .. "}"
end

local function pseudo_stats()
	local stats = {}
	for _, category in ipairs(dofile(src .. "/Data/TradeSiteStats.lua")) do
		if category.id == "pseudo" then
			for _, entry in ipairs(category.entries) do
				stats[#stats + 1] = obj({ { "id", str(entry.id) }, { "text", str(entry.text) } })
			end
		end
	end
	assert(#stats > 0, "no pseudo stats")
	return "[" .. table.concat(stats, ",") .. "]"
end

local function currency_names()
	local names = dofile(script_dir .. "/load_data_file.lua")(src, "currency_names")
	local parts = {}
	for _, id in ipairs(sorted_string_keys(names)) do
		parts[#parts + 1] = str(id) .. ":" .. str(names[id])
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local json = obj({
	{ "game", str(game) },
	{ "upstream_commit", str(upstream_commit) },
	{ "query_mods", query_mods() },
	{ "pseudo_stats", pseudo_stats() },
	{ "currency_names", currency_names() },
})
local file = assert(io.open(out_path, "w"))
file:write(json, "\n")
file:close()
