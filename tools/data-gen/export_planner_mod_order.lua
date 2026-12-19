-- Stat order for advanced copies of unique items (Item.lua, uniqueModStatOrder).
return function(src, codec)
	local exact, normalized = {}, {}
	local function record(orders, line, order)
		orders[line] = math.min(orders[line] or math.huge, order)
	end
	for _, mod in pairs(dofile(src .. "/Data/ModItemExclusive.lua")) do
		for index, line in ipairs(mod) do
			local key = line:lower():gsub("\n", " ")
			local normal = key:gsub("%d+%.?%d*", "#"):gsub("%(%-?#%-#%)", "#")
			record(exact, key, mod.statOrder[index])
			record(normalized, normal, mod.statOrder[index])
		end
	end
	local function encode(orders)
		local keys, entries = {}, {}
		for key in pairs(orders) do keys[#keys + 1] = key end
		table.sort(keys)
		for _, key in ipairs(keys) do
			entries[#entries + 1] = codec.str(key) .. ":" .. codec.num(orders[key])
		end
		return "{" .. table.concat(entries, ",\n") .. "}"
	end
	return '{"exact":' .. encode(exact) .. ',"normalised":' .. encode(normalized) .. '}'
end
