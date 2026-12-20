-- Loads modifier pools from an extractor result or from the pinned Lua export for data parity.
return function(src, extracted_path)
	if extracted_path and extracted_path ~= "" then
		local file = assert(io.open(extracted_path))
		local raw = file:read("*a")
		file:close()
		local extracted, _, err = require("dkjson").decode(raw)
		assert(extracted, err)
		for _, rules in pairs(extracted.scalability) do
			for _, rule in ipairs(rules) do
				rule.isScalable = rule.scalable
			end
		end
		for _, pool in pairs(extracted.pools) do
			for _, mod in pairs(pool) do
				for i, line in ipairs(mod.lines) do
					mod[i] = line
				end
				mod.lines = nil
			end
		end
		return function(name)
			if name == "ModScalability" then
				return extracted.scalability
			end
			return assert(extracted.pools[name], "missing extracted modifier pool " .. name)
		end
	end
	return function(name)
		return dofile(src .. "/Data/" .. name .. ".lua")
	end
end
