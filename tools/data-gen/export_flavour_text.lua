-- Encodes the flavour text of unique items (`Data/FlavourText.lua`) as a JSON fragment for the game
-- data bundle, in upstream order. Returns a function `(src, codec, array) -> flavour_text_json`.

return function(src, codec, array)
	local str = codec.str
	return array(dofile(src .. "/Data/FlavourText.lua"), function(entry)
		return string.format(
			'{"id":%s,"name":%s,"text":%s}',
			str(entry.id),
			str(entry.name),
			array(entry.text, str)
		)
	end)
end
