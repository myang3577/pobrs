-- Exports the PoE 2 jewel radii (`data.jewelRadii["0_1"]` in `Modules/Data.lua`), with
-- `PassiveTreeJewelDistanceMultiplier` (`Data/Misc.lua`) already applied to `inner` and `outer`.
-- The `col` color code `^xRRGGBB` becomes `#rrggbb`.
-- Returns a function `(src, codec, array, load_data_file) -> jewel_radii_json`.

local function data_literal(source, name)
	local start = source:find("\n" .. name .. " = {", 1, true)
	assert(start, "missing " .. name .. " in Modules/Data.lua")
	local body_start = source:find("{", start, true)
	local body_end = source:find("\n}\n", body_start, true)
	assert(body_end, "unterminated " .. name)
	local chunk = assert(load("return " .. source:sub(body_start, body_end + 2), "=" .. name, "t", {}))
	return chunk()
end

return function(src, codec, array, load_data_file)
	local misc = load_data_file(src, "misc")
	local multiplier = misc.gameConstants and misc.gameConstants["PassiveTreeJewelDistanceMultiplier"]
	assert(type(multiplier) == "number" and multiplier > 0, "missing PassiveTreeJewelDistanceMultiplier")

	local file = assert(io.open(src .. "/Modules/Data.lua", "rb"))
	local source = file:read("*a"):gsub("\r\n", "\n")
	file:close()

	local all_radii = data_literal(source, "data.jewelRadii")
	local radii = all_radii["0_1"]
	assert(type(radii) == "table" and #radii > 0, 'missing data.jewelRadii["0_1"]')

	return array(radii, function(entry)
		assert(type(entry.label) == "string", "jewel radius entry missing label")
		assert(type(entry.inner) == "number", "jewel radius entry missing inner")
		assert(type(entry.outer) == "number", "jewel radius entry missing outer")
		local hex = type(entry.col) == "string" and entry.col:match("^%^x(%x%x%x%x%x%x)$")
		assert(hex, "jewel radius entry missing col")
		return string.format(
			'{"label":%s,"inner":%s,"outer":%s,"color":%s,"increased":%s}',
			codec.str(entry.label),
			codec.num(entry.inner * multiplier),
			codec.num(entry.outer * multiplier),
			codec.str("#" .. hex:lower()),
			tostring(entry.increased == true)
		)
	end)
end
