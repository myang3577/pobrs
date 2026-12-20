-- Exports PoE 1 vestigial implicit modifiers (`Data/Vestigial.lua` + `Data/ModItemExclusive.lua`).
-- Returns a function `(src, codec, array, load_mods) -> vestigial_json`.

local function sorted_keys(tbl)
	local keys = {}
	for key in pairs(tbl) do
		keys[#keys + 1] = key
	end
	table.sort(keys)
	return keys
end

local function extract_lines(mod)
	local lines = {}
	for i = 1, #mod do
		if type(mod[i]) == "string" then
			lines[#lines + 1] = mod[i]
		end
	end
	return lines
end

return function(src, codec, array, load_mods)
	local mappings = dofile(src .. "/Data/Vestigial.lua")
	local exclusive = load_mods("ModItemExclusive")
	local str = codec.str
	local encoded = {}
	for _, id in ipairs(sorted_keys(mappings)) do
		local titles = mappings[id]
		local unique_title = type(titles) == "table" and titles[1] or nil
		local mod = id:find("^Divergent") and exclusive[id] or nil
		if type(unique_title) == "string" and unique_title ~= "" and mod then
			local lines = extract_lines(mod)
			if #lines > 0 then
				encoded[#encoded + 1] = "{"
					.. str("id") .. ":" .. str(id) .. ","
					.. str("unique_title") .. ":" .. str(unique_title) .. ","
					.. str("group") .. ":" .. str(mod.group or "") .. ","
					.. str("lines") .. ":" .. array(lines, str) .. ","
					.. str("mod_tags") .. ":" .. array(mod.modTags or {}, str)
					.. "}"
			end
		end
	end
	return "[\n" .. table.concat(encoded, ",\n") .. "\n]"
end
