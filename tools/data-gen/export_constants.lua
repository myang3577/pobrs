-- Exports a normalized `GameConstantsBundle` JSON file from an upstream PoB `Data/Misc.lua` and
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

-- Exported skill types use names, so values stay stable if upstream renumbers them.
local skill_type_names = {}
for name, value in pairs(SkillType) do
	skill_type_names[value] = name
end

local ESCAPES = {
	["\\"] = "\\\\",
	['"'] = '\\"',
	["\b"] = "\\b",
	["\f"] = "\\f",
	["\n"] = "\\n",
	["\r"] = "\\r",
	["\t"] = "\\t",
}

local function str(val)
	assert(type(val) == "string", "expected string, got " .. type(val))
	local escaped = val:gsub('[%c\\"]', function(ch)
		return ESCAPES[ch] or string.format("\\u%04x", ch:byte())
	end)
	return '"' .. escaped .. '"'
end

local function num(val)
	assert(type(val) == "number" and val == val and val ~= math.huge and val ~= -math.huge, "bad number")
	return string.format("%.17g", val)
end

local function sorted_string_keys(tbl)
	local keys = {}
	for key in pairs(tbl) do
		assert(type(key) == "string", "expected string key, got " .. type(key))
		keys[#keys + 1] = key
	end
	table.sort(keys)
	return keys
end

local function is_array(tbl)
	local count = 0
	for _ in pairs(tbl) do
		count = count + 1
	end
	return count == #tbl
end

-- Encodes any plain Lua value as JSON. Tables with only 1..n keys become arrays, others objects.
-- Nested mods (in `LIST` values) encode like top-level mod templates.
-- `skillType` and `skillTypeList` fields hold numeric `SkillType` values and export as names.
local encode
local encode_mod

local function is_mod(value)
	return type(value.name) == "string" and type(value.type) == "string" and value.keywordFlags ~= nil
end

local function encode_skill_type(value)
	return str(assert(skill_type_names[value], "unknown skill type " .. tostring(value)))
end

local function encode_field(key, value)
	if key == "skillType" then
		return encode_skill_type(value)
	elseif key == "skillTypeList" then
		local parts = {}
		for i, item in ipairs(value) do
			parts[i] = encode_skill_type(item)
		end
		return "[" .. table.concat(parts, ",") .. "]"
	end
	return encode(value)
end

function encode(value)
	local kind = type(value)
	if value == nil then
		return "null"
	elseif kind == "boolean" then
		return tostring(value)
	elseif kind == "number" then
		return num(value)
	elseif kind == "string" then
		return str(value)
	end
	assert(kind == "table", "cannot encode " .. kind)
	if is_mod(value) then
		return encode_mod(value)
	end
	local parts = {}
	if is_array(value) then
		for i, item in ipairs(value) do
			parts[i] = encode(item)
		end
		return "[" .. table.concat(parts, ",") .. "]"
	end
	for _, key in ipairs(sorted_string_keys(value)) do
		parts[#parts + 1] = str(key) .. ":" .. encode_field(key, value[key])
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Boolean constants, such as `enable_weapon_sets`, export as 1 or 0.
local function count_keys(tbl)
	local count = 0
	for _ in pairs(tbl) do
		count = count + 1
	end
	return count
end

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

-- Same shape as `makeSkillMod`, `makeFlagMod`, and `makeSkillDataMod` in upstream Data.lua. Some
-- upstream mods pass a tag where `flags` or `keywordFlags` belong. Treat those as leading tags.
local normalized_count = 0
local dropped_count = 0

local function make_mod(name, mod_type, value, flags, keyword_flags, ...)
	local tags = {}
	for _, tag in ipairs({ ... }) do
		-- Upstream calls `skill("Damage", nil, ModFlag.Spell, 0, tag)` where it means `mod`. The
		-- numbers there are not tags.
		if type(tag) == "table" then
			tags[#tags + 1] = tag
		else
			dropped_count = dropped_count + 1
		end
	end
	for _, misplaced in ipairs({ keyword_flags, flags }) do
		if type(misplaced) == "table" then
			table.insert(tags, 1, misplaced)
		end
	end
	if type(flags) == "table" or type(keyword_flags) == "table" then
		normalized_count = normalized_count + 1
	end
	local mod = {
		name = name,
		type = mod_type,
		value = value,
		flags = type(flags) == "number" and flags or 0,
		keywordFlags = type(keyword_flags) == "number" and keyword_flags or 0,
	}
	for i, tag in ipairs(tags) do
		mod[i] = tag
	end
	return mod
end
local function make_flag(name, ...)
	return make_mod(name, "FLAG", true, 0, 0, ...)
end
local function make_skill_data(key, value, ...)
	return make_mod("SkillData", "LIST", { key = key, value = value }, 0, 0, ...)
end

local SCALAR_FIELDS = { div = true, mult = true, value = true, base = true }

function encode_mod(mod)
	local tags = {}
	for i, tag in ipairs(mod) do
		assert(type(tag) == "table" and type(tag.type) == "string", "bad tag on " .. mod.name)
		tags[i] = encode(tag)
	end
	assert(#tags == #mod, "sparse tags on " .. mod.name)
	return "{" .. table.concat({
		'"name":' .. str(mod.name),
		'"mod_type":' .. str(mod.type),
		'"value":' .. encode(mod.value),
		'"flags":' .. num(mod.flags),
		'"keyword_flags":' .. num(mod.keywordFlags),
		'"tags":[' .. table.concat(tags, ",") .. "]",
	}, ",") .. "}"
end

local function encode_scalars(owner, parts)
	for _, field in ipairs({ "div", "mult", "value", "base" }) do
		parts[#parts + 1] = str(field) .. ":" .. (owner[field] == nil and "null" or num(owner[field]))
	end
end

-- A group is an unnamed list of mods with its own scalars. Upstream scales its mods separately.
local function encode_group(stat, group)
	for key in pairs(group) do
		assert(type(key) == "number" or SCALAR_FIELDS[key], "unknown group field on " .. stat)
	end
	local mods = {}
	for i, mod in ipairs(group) do
		assert(mod.name, "nested group on " .. stat)
		mods[i] = encode_mod(mod)
	end
	local parts = { '"mods":[' .. table.concat(mods, ",") .. "]" }
	encode_scalars(group, parts)
	return "{" .. table.concat(parts, ",") .. "}"
end

local function encode_entry(stat, entry)
	for key in pairs(entry) do
		local known = type(key) == "number" or SCALAR_FIELDS[key] or key == "skillFlag"
		assert(known, "unknown field " .. tostring(key) .. " on " .. stat)
	end
	local mods, groups = {}, {}
	for i, item in ipairs(entry) do
		if item.name then
			mods[#mods + 1] = encode_mod(item)
		else
			groups[#groups + 1] = encode_group(stat, item)
		end
	end
	assert(#mods + #groups == #entry, "sparse entry " .. stat)
	local parts = { '"mods":[' .. table.concat(mods, ",") .. "]" }
	parts[#parts + 1] = '"groups":[' .. table.concat(groups, ",") .. "]"
	encode_scalars(entry, parts)
	local flag = entry.skillFlag
	parts[#parts + 1] = '"skill_flag":' .. (flag == nil and "null" or str(flag))
	return "{" .. table.concat(parts, ",") .. "}"
end

local function skill_stat_map(map)
	local parts = {}
	for _, stat in ipairs(sorted_string_keys(map)) do
		parts[#parts + 1] = str(stat) .. ":" .. encode_entry(stat, map[stat])
	end
	return "{" .. table.concat(parts, ",") .. "}", #parts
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
local stat_map_source = loadfile(src .. "/Data/SkillStatMap.lua")
local stat_map_json, stat_count = skill_stat_map(stat_map_source()(make_mod, make_flag, make_skill_data))

local out = assert(io.open(out_path, "w"))
out:write("{", table.concat({
	'"game":' .. str(game),
	'"upstream_commit":' .. str(upstream_commit),
	'"character_constants":' .. number_map(misc.characterConstants),
	'"game_constants":' .. number_map(misc.gameConstants),
	'"monster_constants":' .. number_map(misc.monsterConstants),
	'"monster_tables":' .. monster_tables(misc),
	'"skill_stat_map":' .. stat_map_json,
	'"misc_constants":' .. number_map(misc_constants),
	'"high_precision_mods":' .. precision_json,
}, ","), "}\n")
out:close()
io.stderr:write(string.format(
	"exported %d skill stats, %d misc constants, %d high precision mods (%d misplaced tags moved, "
		.. "%d non-tag values dropped)\n",
	stat_count,
	count_keys(misc_constants),
	precision_count,
	normalized_count,
	dropped_count
))
