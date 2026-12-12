-- Encodes the PoE 1 tattoos and runegrafts as a JSON fragment for the game data bundle.
-- Returns a function `(src, codec, array) -> tattoos_json`.

-- The upstream keystone table has one ascendancy tattoo without a name or stats.
local function is_named(tattoo)
	return tattoo.dn ~= ""
end

local function encode_tattoo(tattoo, codec, array)
	local str = codec.str
	return string.format(
		'{"name":%s,"icon":%s,"active_effect_image":%s,"stats":%s,"target_type":%s,"target_value":%s,'
			.. '"min_connected":%s,"legacy":%s,"override_type":%s}',
		str(tattoo.dn),
		str(tattoo.icon),
		str(tattoo.activeEffectImage),
		array(tattoo.sd, str),
		str(tattoo.targetType),
		str(tattoo.targetValue),
		codec.num(tattoo.MinimumConnected),
		tattoo.legacy and "true" or "false",
		str(tattoo.overrideType)
	)
end

return function(src, codec, array)
	local tattoos = {}
	for _, tattoo in pairs(dofile(src .. "/Data/TattooPassives.lua").nodes) do
		if is_named(tattoo) then
			tattoos[#tattoos + 1] = tattoo
		end
	end
	table.sort(tattoos, function(a, b)
		return a.dn < b.dn
	end)
	return array(tattoos, function(tattoo)
		return encode_tattoo(tattoo, codec, array)
	end)
end
