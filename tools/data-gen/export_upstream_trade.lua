-- Exports upstream's trade data (`Data/QueryMods.lua`, `Data/TradeSiteStats.lua`,
-- `Data/CurrencyNames.lua`, plus `PearlOfTsoatha` for PoE 1) for `task data:parity`.
-- Also writes `TRADE_STATS_OUT` with the raw category array from `Data/TradeSiteStats.lua`
-- so `data:parity` can run `pob-data-gen export-trade --stats-file` completely offline.
-- Run inside the pobrs-lua-parity Docker image (--network none) by `check_data_parity.sh`.

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("TRADE_OUT"), "TRADE_OUT must be set")
local stats_out_path = assert(os.getenv("TRADE_STATS_OUT"), "TRADE_STATS_OUT must be set")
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

local ENTRY_FIELDS = {
	tradeMod = true,
	specialCaseData = true,
	sign = true,
	inverseKey = true,
	invertOnNegative = true,
	usePositiveSign = true,
}

local function query_mod(key, entry)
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

local PEARL_STAT_HASH = "4089743927"
local function pearl_mods()
	dofile("HeadlessWrapper.lua")
	local supports = dofile(src .. "/Data/PearlSupports.lua")
	local entries = {}
	for slot = 1, 4 do
		for support = 1, #supports do
			local stats = {
				local_pearl_random_support_gem_2_level = 20,
				local_pearl_random_support_gem_2_slot_index = slot,
				local_pearl_random_support_gem_2_index = support,
			}
			local text = table.concat(data.describeStats(stats, "stat_descriptions"), " ")
			local id = string.format("explicit.stat_%s|%d|%d", PEARL_STAT_HASH, slot, support)
			local key = string.format("%d_%03d", slot, support)
			entries[#entries + 1] = str(key) .. ":" .. obj({
				{ "trade_id", str(id) },
				{ "text", str(text) },
				{ "ranges", "{" .. str("Ring") .. ":[1,1]}" },
			})
		end
	end
	return "{" .. table.concat(entries, ",") .. "}"
end

local function query_mods()
	local mods = dofile(src .. "/Data/QueryMods.lua")
	local groups = {}
	for _, mod_type in ipairs(sorted_string_keys(mods)) do
		local entries = {}
		for _, key in ipairs(sorted_string_keys(mods[mod_type])) do
			entries[#entries + 1] = str(key) .. ":" .. query_mod(key, mods[mod_type][key])
		end
		groups[mod_type] = "{" .. table.concat(entries, ",") .. "}"
	end
	if game == "poe1" then
		groups.PearlOfTsoatha = pearl_mods()
	end
	local parts = {}
	for _, mod_type in ipairs(sorted_string_keys(groups)) do
		parts[#parts + 1] = str(mod_type) .. ":" .. groups[mod_type]
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local raw_stats = dofile(src .. "/Data/TradeSiteStats.lua")

local function pseudo_stats()
	local stats = {}
	for _, category in ipairs(raw_stats) do
		if category.id == "pseudo" then
			for _, entry in ipairs(category.entries) do
				stats[#stats + 1] = obj({ { "id", str(entry.id) }, { "text", str(entry.text) } })
			end
		end
	end
	assert(#stats > 0, "no pseudo stats")
	return "[" .. table.concat(stats, ",") .. "]"
end

local function encode_raw_stats()
	local cats = {}
	for _, category in ipairs(raw_stats) do
		local entries = {}
		for _, entry in ipairs(category.entries) do
			entries[#entries + 1] = obj({ { "id", str(entry.id) }, { "text", str(entry.text) } })
		end
		cats[#cats + 1] = obj({
			{ "id", str(category.id) },
			{ "entries", "[" .. table.concat(entries, ",") .. "]" },
		})
	end
	return "[" .. table.concat(cats, ",") .. "]"
end

local json = obj({
	{ "game", str(game) },
	{ "upstream_commit", str("upstream") },
	{ "query_mods", query_mods() },
	{ "pseudo_stats", pseudo_stats() },
	{ "stats", "[]" },
	{ "wordings", "[]" },
	{ "currency_names", "{}" },
})
local file = assert(io.open(out_path, "w"))
file:write(json, "\n")
file:close()

local stats_file = assert(io.open(stats_out_path, "w"))
stats_file:write(encode_raw_stats(), "\n")
stats_file:close()
