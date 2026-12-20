-- Encodes item affix pools (`ModExplicit`, `ModMaster`, `ModJewel*`, `ModFlask`, `ModTincture`,
-- `ModGraft`, `ModCharm`)
-- and PoE 1 cluster jewel definitions (`ClusterJewels.lua`) as JSON fragments for the game data
-- bundle, and the value rules of modifier lines (`ModScalability.lua`). Returns a function
-- `(game, src, codec, array, craft_sources, load_mods, load_data_file) -> affixes_json, clusters_json,
-- counts, scalability_json`.

local AFFIX_TYPES = {
	Prefix = "prefix",
	Suffix = "suffix",
	Corrupted = "corrupted",
	Implicit = "implicit",
	Exarch = "exarch",
	Eater = "eater",
	Synthesis = "synthesis",
	ScourgeUpside = "scourge_upside",
	ScourgeDownside = "scourge_downside",
}

-- The keys of `data.runeInfluences` in PoE 2 `Modules/Data.lua`, which needs the whole application.
-- Only an item with an influence rune rolls their modifiers.
local RUNE_INFLUENCES = {
	chronomancy = true, marksman = true, decay = true, berserking = true, destruction = true, soul = true,
}

local POE1_MOD_SOURCES = {
	{ source = "explicit", file = "ModExplicit", keyed = true },
	{ source = "master", table = "master_mods", keyed = false },
	{ source = "jewel", file = "ModJewel", keyed = true },
	{ source = "abyss_jewel", file = "ModJewelAbyss", keyed = true },
	{ source = "cluster_jewel", file = "ModJewelCluster", keyed = true },
	{ source = "flask", file = "ModFlask", keyed = true },
	{ source = "tincture", file = "ModTincture", keyed = true },
	{ source = "graft", file = "ModGraft", keyed = true },
	{ source = "charm", file = "ModJewelCharm", keyed = true },
}

local POE2_MOD_SOURCES = {
	{ source = "explicit", file = "ModItem", keyed = true },
	{ source = "jewel", file = "ModJewel", keyed = true },
	{ source = "flask", file = "ModFlask", keyed = true },
	{ source = "charm", file = "ModCharm", keyed = true },
	{ source = "prosperos_coin", file = "ModAssassinCoin", keyed = true },
}

local CLUSTER_LIMITS = {
	Small = { max_notables = 1, max_sockets = 0 },
	Medium = { max_notables = 2, max_sockets = 1 },
	Large = { max_notables = 3, max_sockets = 2 },
}

local RADIUS_NODE_PREFIXES = {
	[1] = "Small Passive Skills in Radius also grant ",
	[2] = "Notable Passive Skills in Radius also grant ",
}

local RADIUS_SOURCES = { jewel = true, emotion = true, desecrated = true }

local function sorted_string_keys(tbl, predicate)
	local keys = {}
	for key, value in pairs(tbl or {}) do
		if type(key) == "string" and (predicate == nil or predicate(value)) then
			keys[#keys + 1] = key
		end
	end
	table.sort(keys)
	return keys
end

local function is_true(value)
	return value == true
end

local function has_positive_weight(vals)
	for _, value in ipairs(vals or {}) do
		if type(value) == "number" and value > 0 then
			return true
		end
	end
	return false
end

local function is_elevated_affix(mod)
	return type(mod.affix) == "string" and mod.affix:find("Elevated", 1, true) ~= nil
end

local function is_rune_influenced(mod)
	for i, key in ipairs(mod.weightKey or {}) do
		if RUNE_INFLUENCES[key] and mod.weightVal[i] > 0 then
			return true
		end
	end
	return false
end

local function is_delve_affix(mod)
	return mod.affix == "Subterranean" or mod.affix == "of the Underground"
end

-- Mirrors PoE 2 `Modules/Data.lua`: Time-Lost jewel radius mods store only the granted stat and
-- rely on load-time prefixing by `nodeType`.
local function jewel_radius_prefix(game, source, key, mod)
	if game ~= "poe2" or not RADIUS_SOURCES[source] or type(key) ~= "string" then
		return nil
	end
	if not key:find("JewelRadius", 1, true) and not key:find("AbyssModRadiusJewel", 1, true) then
		return nil
	end
	return RADIUS_NODE_PREFIXES[mod.nodeType]
end

local function extract_lines(game, source, key, mod)
	local lines = {}
	for i = 1, #mod do
		if type(mod[i]) == "string" then
			lines[#lines + 1] = mod[i]
		end
	end
	local prefix = jewel_radius_prefix(game, source, key, mod)
	if prefix and #lines > 0 then
		lines[1] = prefix .. lines[1]
	end
	return lines
end

local function encode_obj(fields, str)
	local parts = {}
	for _, field in ipairs(fields) do
		if field[2] ~= nil then
			parts[#parts + 1] = str(field[1]) .. ":" .. field[2]
		end
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local function encode_affix(game, source, key, id, mod, codec, array)
	local affix_type = AFFIX_TYPES[mod.type]
	if not affix_type then
		return nil
	end
	if game == "poe1" and (source == "jewel" or source == "abyss_jewel") and is_delve_affix(mod) then
		-- Only a fossil gives the Delve modifiers of jewels (`ItemClass:CheckIfModIsDelve`).
		source = "fossil"
	end
	local lines = extract_lines(game, source, key, mod)
	if #lines == 0 then
		return nil
	end
	local allowed_types = sorted_string_keys(mod.types, is_true)
	local weight_keys = mod.weightKey or {}
	local weight_vals = mod.weightVal or {}
	if affix_type == "corrupted" and source == "abyss_jewel" then
		-- The other jewels and items have their own corruption implicits.
		weight_keys = { "abyss_jewel" }
	end
	local keep_elevated = game == "poe1" and source == "explicit" and is_elevated_affix(mod) and #weight_keys > 0
	-- A modifier without types and weights fits every item of its source.
	local rollable = #weight_keys == 0 or has_positive_weight(weight_vals) or keep_elevated
	if #allowed_types == 0 and not rollable then
		return nil
	end
	if affix_type == "corrupted" and source ~= "glimpse_of_chaos" then
		-- Jewel pools also hold the corruption implicits of jewels.
		source = "corrupted"
	elseif game == "poe2" and source == "explicit" and is_rune_influenced(mod) then
		source = "rune_influenced"
	end
	local mult_keys = mod.weightMultiplierKey or {}
	local mult_vals = mod.weightMultiplierVal or {}
	local stat_order = mod.statOrder or {}
	local str, num = codec.str, codec.num
	return encode_obj({
		{ "id", str(id) },
		{ "affix_type", str(affix_type) },
		{ "source", str(source) },
		{ "affix_name", str(mod.affix or "") },
		{ "lines", array(lines, str) },
		{ "level", num(mod.level or 1) },
		{ "group", str(mod.group or "") },
		{ "mod_tags", array(mod.modTags or {}, str) },
		{ "stat_order", #stat_order > 0 and array(stat_order, num) or nil },
		{ "weight_keys", array(weight_keys, str) },
		{ "weight_vals", array(weight_vals, num) },
		{ "weight_multiplier_keys", #mult_keys > 0 and array(mult_keys, str) or nil },
		{ "weight_multiplier_vals", #mult_vals > 0 and array(mult_vals, num) or nil },
		{ "allowed_types", #allowed_types > 0 and array(allowed_types, str) or nil },
	}, str)
end

local function export_affixes(game, src, codec, array, craft_sources, load_mods, load_data_file)
	local specs = game == "poe1" and POE1_MOD_SOURCES or POE2_MOD_SOURCES
	local encoded = {}
	local seen_ids = {}
	for _, spec in ipairs(specs) do
		local tbl = spec.keyed and load_mods(spec.file) or load_data_file(src, spec.table)
		if spec.keyed then
			-- The corruption implicits of cluster jewels are those of the other jewels.
			local keys = sorted_string_keys(tbl, function(mod)
				return not (mod.type == "Corrupted" and spec.source == "cluster_jewel")
			end)
			for _, key in ipairs(keys) do
				local id = seen_ids[key] and (spec.source .. ":" .. key) or key
				local entry = encode_affix(game, spec.source, key, id, tbl[key], codec, array)
				if entry then
					seen_ids[id] = true
					encoded[#encoded + 1] = entry
				end
			end
		else
			for index, mod in ipairs(tbl) do
				local id = spec.source .. "_" .. tostring(index)
				local entry = encode_affix(game, spec.source, nil, id, mod, codec, array)
				if entry then
					seen_ids[id] = true
					encoded[#encoded + 1] = entry
				end
			end
		end
	end
	for _, entry in ipairs(craft_sources(game, src, load_mods)) do
		local id = seen_ids[entry.id] and (entry.source .. ":" .. entry.id) or entry.id
		local affix = encode_affix(game, entry.source, entry.key or entry.id, id, entry.mod, codec, array)
		if affix then
			seen_ids[id] = true
			encoded[#encoded + 1] = affix
		end
	end
	return "[\n" .. table.concat(encoded, ",\n") .. "\n]", #encoded
end

local function encode_cluster_skill(id, skill, codec, array)
	local str = codec.str
	return encode_obj({
		{ "id", str(id) },
		{ "name", str(assert(skill.name, id .. " has no name")) },
		{ "tag", str(assert(skill.tag, id .. " has no tag")) },
		{ "stats", array(assert(skill.stats, id .. " has no stats"), str) },
		{ "enchant", array(assert(skill.enchant, id .. " has no enchant"), str) },
	}, str)
end

local function export_cluster_jewels(src, codec, array)
	local data = dofile(src .. "/Data/ClusterJewels.lua")
	local base_names = sorted_string_keys(data.jewels)
	table.sort(base_names, function(a, b)
		local sa = assert(data.jewels[a].sizeIndex, a .. " has no sizeIndex")
		local sb = assert(data.jewels[b].sizeIndex, b .. " has no sizeIndex")
		if sa ~= sb then
			return sa < sb
		end
		return a < b
	end)
	local str, num = codec.str, codec.num
	local encoded = {}
	for _, base_name in ipairs(base_names) do
		local jewel = data.jewels[base_name]
		local limits = assert(CLUSTER_LIMITS[jewel.size], "no limits for the size of " .. base_name)
		local skill_ids = sorted_string_keys(jewel.skills)
		local skills = {}
		for i, skill_id in ipairs(skill_ids) do
			skills[i] = encode_cluster_skill(skill_id, jewel.skills[skill_id], codec, array)
		end
		encoded[#encoded + 1] = encode_obj({
			{ "base_name", str(base_name) },
			{ "size", str(jewel.size) },
			{ "min_nodes", num(jewel.minNodes) },
			{ "max_nodes", num(jewel.maxNodes) },
			{ "max_notables", num(limits.max_notables) },
			{ "max_sockets", num(limits.max_sockets) },
			{ "skills", "[" .. table.concat(skills, ",") .. "]" },
		}, str)
	end
	return "[\n" .. table.concat(encoded, ",\n") .. "\n]", #encoded
end

-- The rules for rolls and magnitudes of each modifier line, as a JSON object.
local function export_mod_scalability(load_mods, codec, array)
	local tbl = load_mods("ModScalability")
	local function encode_rule(rule)
		return encode_obj({
			{ "scalable", rule.isScalable and "true" or "false" },
			{ "formats", array(rule.formats or {}, codec.str) },
		}, codec.str)
	end
	local encoded = {}
	for i, line in ipairs(sorted_string_keys(tbl)) do
		encoded[i] = codec.str(line) .. ":" .. array(tbl[line], encode_rule)
	end
	return "{\n" .. table.concat(encoded, ",\n") .. "\n}"
end

return function(game, src, codec, array, craft_sources, load_mods, load_data_file)
	local affixes_json, affix_count =
		export_affixes(game, src, codec, array, craft_sources, load_mods, load_data_file)
	local clusters_json, cluster_count = nil, 0
	if game == "poe1" then
		clusters_json, cluster_count = export_cluster_jewels(src, codec, array)
	end
	return affixes_json, clusters_json, affix_count, cluster_count, export_mod_scalability(load_mods, codec, array)
end
