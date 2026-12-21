-- Shared JSON encoding for upstream skill stat maps and base modifiers, and JSON value helpers
-- for the export scripts. Load it with `dofile` from the directory of the running script.
--
-- Callers build `codec.skill_type_names` from upstream `SkillType` before encoding.
-- Exported skill types use names, so values stay stable if upstream renumbers them.

local codec = { skill_type_names = {}, normalized_count = 0, dropped_count = 0, invalid_count = 0 }

local ESCAPES = {
	["\\"] = "\\\\",
	['"'] = '\\"',
	["\b"] = "\\b",
	["\f"] = "\\f",
	["\n"] = "\\n",
	["\r"] = "\\r",
	["\t"] = "\\t",
}

function codec.str(val)
	assert(type(val) == "string", "expected string, got " .. type(val))
	local escaped = val:gsub('[%c\\"]', function(ch)
		return ESCAPES[ch] or string.format("\\u%04x", ch:byte())
	end)
	return '"' .. escaped .. '"'
end

function codec.num(val)
	assert(type(val) == "number" and val == val and val ~= math.huge and val ~= -math.huge, "bad number")
	return string.format("%.17g", val)
end

local str, num = codec.str, codec.num

function codec.sorted_string_keys(tbl)
	local keys = {}
	for key in pairs(tbl) do
		assert(type(key) == "string", "expected string key, got " .. type(key))
		keys[#keys + 1] = key
	end
	table.sort(keys)
	return keys
end

local sorted_string_keys = codec.sorted_string_keys

-- PoE 2 1.0 renamed these skill types. The engines still use the older names.
local SKILL_TYPE_ALIASES = {
	Hit = "Damage",
	ShieldSkill = "RequiresShield",
	Strike = "MeleeSingleTarget",
	TriggersOtherSkill = "Triggers",
	TriggeredByTrap = "Trapped",
}

function codec.build_skill_type_names(skill_types)
	local names = {}
	for _, name in ipairs(sorted_string_keys(skill_types)) do
		local value = skill_types[name]
		local canonical = SKILL_TYPE_ALIASES[name] or name
		assert(
			skill_types[canonical] == nil or skill_types[canonical] == value,
			"SkillType alias " .. name .. " has a different value from " .. canonical
		)
		local previous = names[value]
		if previous ~= nil and previous ~= canonical then
			error("duplicate SkillType value " .. value .. " for " .. previous .. " and " .. name)
		end
		names[value] = canonical
	end
	return names
end

function codec.is_array(tbl)
	local count = 0
	for _ in pairs(tbl) do
		count = count + 1
	end
	return count == #tbl
end

local is_array = codec.is_array

-- Encodes any plain Lua value as JSON. Tables with only 1..n keys become arrays, others objects.
-- Nested mods (in `LIST` values) encode like top-level mod templates.
-- `skillType` and `skillTypeList` fields hold numeric `SkillType` values and export as names.
local encode
local encode_mod

local function is_mod(value)
	return type(value.name) == "string" and type(value.type) == "string" and value.keywordFlags ~= nil
end

local function encode_skill_type(value)
	return str(assert(codec.skill_type_names[value], "unknown skill type " .. tostring(value)))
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
	if value == nil or value == codec.null then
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

codec.encode = encode
-- Encodes as `null`. It keeps the key of a field that has no value.
codec.null = {}

-- Same shape as `makeSkillMod`, `makeFlagMod`, and `makeSkillDataMod` in upstream Data.lua. Some
-- upstream mods pass a tag where `flags` or `keywordFlags` belong. Treat those as leading tags.
function codec.make_mod(name, mod_type, value, flags, keyword_flags, ...)
	local tags = {}
	for _, tag in ipairs({ ... }) do
		-- Upstream calls `skill("Damage", nil, ModFlag.Spell, 0, tag)` where it means `mod`. The
		-- numbers there are not tags.
		if type(tag) == "table" then
			tags[#tags + 1] = tag
		else
			codec.dropped_count = codec.dropped_count + 1
		end
	end
	for _, misplaced in ipairs({ keyword_flags, flags }) do
		if type(misplaced) == "table" then
			table.insert(tags, 1, misplaced)
		end
	end
	if type(flags) == "table" or type(keyword_flags) == "table" then
		codec.normalized_count = codec.normalized_count + 1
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

function codec.make_flag(name, ...)
	return codec.make_mod(name, "FLAG", true, 0, 0, ...)
end

function codec.make_skill_data(key, value, ...)
	return codec.make_mod("SkillData", "LIST", { key = key, value = value }, 0, 0, ...)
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
		local val = owner[field]
		-- A group of flags can have `value = true` (`base_skill_applies_parry`). The engines make a
		-- flag from a nonzero value, so 1 gives the same flag. A false value would not replace the
		-- stat value upstream (`map.value or ...`), so it is not accepted.
		if field == "value" and val == true then
			val = 1
		end
		parts[#parts + 1] = str(field) .. ":" .. (val == nil and "null" or num(val))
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
		local known = type(key) == "number" or SCALAR_FIELDS[key] or key == "skillFlag" or key == "fakeHitAilment"
		assert(known, "unknown field " .. tostring(key) .. " on " .. stat)
	end
	local mods, groups, invalid = {}, {}, 0
	for _, item in ipairs(entry) do
		if item.name and type(item.type) ~= "string" then
			-- Upstream has `mod("Name", nil, 0, flag)` (type omitted) in a few entries. It has no
			-- usable modifier type, so skip the mod and count it.
			invalid = invalid + 1
		elseif item.name then
			mods[#mods + 1] = encode_mod(item)
		else
			groups[#groups + 1] = encode_group(stat, item)
		end
	end
	codec.invalid_count = codec.invalid_count + invalid
	assert(#mods + #groups + invalid == #entry, "sparse entry " .. stat)
	local parts = { '"mods":[' .. table.concat(mods, ",") .. "]" }
	parts[#parts + 1] = '"groups":[' .. table.concat(groups, ",") .. "]"
	encode_scalars(entry, parts)
	local flag = entry.skillFlag
	parts[#parts + 1] = '"skill_flag":' .. (flag == nil and "null" or str(flag))
	if entry.fakeHitAilment ~= nil then
		parts[#parts + 1] = '"fake_hit_ailment":' .. str(entry.fakeHitAilment)
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Returns the JSON object of a `statMap` (stat id -> mapping) and its entry count.
function codec.encode_stat_map(map)
	local parts = {}
	for _, stat in ipairs(sorted_string_keys(map)) do
		parts[#parts + 1] = str(stat) .. ":" .. encode_entry(stat, map[stat])
	end
	return "{" .. table.concat(parts, ",") .. "}", #parts
end

-- Returns the JSON array of a `baseMods` list and its mod count. Both are `nil` for an empty list
-- so callers can omit the field. A mod without a usable type is skipped and counted, as in a
-- `statMap` entry.
function codec.encode_mod_list(list)
	local mods = {}
	local function add(mod)
		assert(mod.name, "baseMods entry without a name")
		if type(mod.type) ~= "string" then
			codec.invalid_count = codec.invalid_count + 1
		else
			mods[#mods + 1] = encode_mod(mod)
		end
	end
	for _, entry in ipairs(list or {}) do
		-- Upstream `ModList:AddList` adds each entry as a mod and does not expand nested groups.
		if not entry.name then
			error("nested baseMods group is not supported")
		end
		add(entry)
	end
	if #mods == 0 then
		return nil, 0
	end
	return "[" .. table.concat(mods, ",") .. "]", #mods
end

return codec
