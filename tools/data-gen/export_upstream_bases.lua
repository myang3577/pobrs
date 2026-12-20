-- Exports only the upstream `Data/Bases/*.lua` table as a JSON array of `BaseItemDef` records.
-- Used by `tools/data-gen/check_data_parity.sh` to compare game-file extraction against upstream
-- at the same game patch.

local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("BASES_OUT"), "BASES_OUT must be set")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str, num = codec.str, codec.num

local function opt(val, fmt)
	return val == nil and "null" or fmt(val)
end

local function array(items, fmt)
	local parts = {}
	for i, item in ipairs(items) do
		parts[i] = fmt(item)
	end
	return "[" .. table.concat(parts, ",") .. "]"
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

local function sorted_keys(tbl, keep)
	local keys = {}
	for key, value in pairs(tbl or {}) do
		if keep(key, value) then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	return keys
end

local function is_string_key(key)
	return type(key) == "string"
end

local function true_keys(tbl)
	return sorted_keys(tbl, function(_, value)
		return value == true
	end)
end

local function string_list(val)
	if val == nil then
		return {}
	elseif type(val) == "string" then
		return { val }
	end
	return val
end

local function string_map(tbl)
	local fields = {}
	for _, key in ipairs(sorted_keys(tbl, is_string_key)) do
		fields[#fields + 1] = { key, str(tbl[key]) }
	end
	return obj(fields)
end

local function list_dir(dir)
	local names = {}
	local pipe = assert(io.popen('ls "' .. dir .. '"'))
	for name in pipe:lines() do
		local base = name:match("^(.+)%.lua$")
		if base then
			names[#names + 1] = base
		end
	end
	pipe:close()
	table.sort(names)
	return names
end

local function encode_weapon(w)
	return obj({
		{ "phys_min", num(w.PhysicalMin or 0) },
		{ "phys_max", num(w.PhysicalMax or 0) },
		{ "fire_min", num(w.FireMin or 0) },
		{ "fire_max", num(w.FireMax or 0) },
		{ "cold_min", num(w.ColdMin or 0) },
		{ "cold_max", num(w.ColdMax or 0) },
		{ "lightning_min", num(w.LightningMin or 0) },
		{ "lightning_max", num(w.LightningMax or 0) },
		{ "chaos_min", num(w.ChaosMin or 0) },
		{ "chaos_max", num(w.ChaosMax or 0) },
		{ "crit_chance_base", num(w.CritChanceBase or 0) },
		{ "attack_rate_base", num(w.AttackRateBase or 0) },
		{ "range", num(w.Range or 0) },
		{ "reload_time_base", opt(w.ReloadTimeBase, num) },
	})
end

local function armor_range(a, poe1_name, poe2_name)
	local fixed = a[poe2_name] or 0
	return num(a[poe1_name .. "BaseMin"] or fixed), num(a[poe1_name .. "BaseMax"] or fixed)
end

local function encode_armor(a)
	local armor_min, armor_max = armor_range(a, "Armour", "Armour")
	local evasion_min, evasion_max = armor_range(a, "Evasion", "Evasion")
	local es_min, es_max = armor_range(a, "EnergyShield", "EnergyShield")
	local ward_min, ward_max = armor_range(a, "Ward", "Ward")
	return obj({
		{ "armour_min", armor_min },
		{ "armour_max", armor_max },
		{ "evasion_min", evasion_min },
		{ "evasion_max", evasion_max },
		{ "energy_shield_min", es_min },
		{ "energy_shield_max", es_max },
		{ "ward_min", ward_min },
		{ "ward_max", ward_max },
		{ "block_chance", num(a.BlockChance or 0) },
		{ "movement_penalty", num(a.MovementPenalty or 0) },
	})
end

local function encode_flask(f)
	return obj({
		{ "life", num(f.life or 0) },
		{ "mana", num(f.mana or 0) },
		{ "duration", num(f.duration or 0) },
		{ "charges_used", num(f.chargesUsed or 0) },
		{ "charges_max", num(f.chargesMax or 0) },
		{ "buff", array(string_list(f.buff), str) },
	})
end

local function encode_tincture(t)
	return obj({
		{ "mana_burn", num(t.manaBurn or 0) },
		{ "cooldown", num(t.cooldown or 0) },
	})
end

local function nested_string_array(val)
	return array(val or {}, function(inner)
		return array(inner, str)
	end)
end

local function encode_base(key, base)
	local req = base.req or {}
	return obj({
		{ "name", str(base.name or key) },
		{ "base_id", opt(base.name and key or base.baseId, str) },
		{ "item_type", str(base.type) },
		{ "sub_type", opt(base.subType, str) },
		{ "socket_limit", opt(base.socketLimit, num) },
		{ "tags", array(true_keys(base.tags), str) },
		{ "influence_tags", base.influenceTags and string_map(base.influenceTags) or nil },
		{ "implicit", opt(base.implicit, str) },
		{ "implicit_mod_types", nested_string_array(base.implicitModTypes) },
		{ "spirit", opt(base.spirit, num) },
		{ "charm_limit", opt(base.charmLimit, num) },
		{ "quality", opt(base.quality, num) },
		{ "req_level", num(req.level or 0) },
		{ "req_str", num(req.str or 0) },
		{ "req_dex", num(req.dex or 0) },
		{ "req_int", num(req.int or 0) },
		{ "hidden", base.hidden and "true" or "false" },
		{ "granted_skills_have_no_reservation", base.grantedSkillsHaveNoReservation and "true" or "false" },
		{ "weapon", opt(base.weapon, encode_weapon) },
		{ "armour", opt(base.armour, encode_armor) },
		{ "flask", opt(base.flask, encode_flask) },
		{ "charm", opt(base.charm, encode_flask) },
		{ "tincture", opt(base.tincture, encode_tincture) },
		{ "flavour_text", base.flavourText and array(base.flavourText, str) or nil },
	})
end

local bases = {}
local dir = src .. "/Data/Bases"
for _, file in ipairs(list_dir(dir)) do
	dofile(dir .. "/" .. file .. ".lua")(bases)
end

local keys = sorted_keys(bases, is_string_key)
local file = assert(io.open(out_path, "w"))
file:write("[")
for i, key in ipairs(keys) do
	file:write(i > 1 and ",\n" or "\n", encode_base(key, bases[key]))
end
file:write("\n]\n")
file:close()
