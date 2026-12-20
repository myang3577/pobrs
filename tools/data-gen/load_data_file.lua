-- Loads the table of an upstream `Data/<file>.lua` file. When `EXTRACTED_DIR` has `<table>.json`,
-- loads the same table that `pob-data-gen prepare-extracted-data-files` extracted from the game
-- files instead. Returns a function `(src, table_name) -> table`.

local FILES = {
	misc = "Misc",
	currency_names = "CurrencyNames",
	character_melee_skills = "CharacterMeleeSkills",
	character_skill_display_mods = "CharacterSkillDisplayMods",
	master_mods = "ModMaster",
	viscera = "Viscera",
}

return function(src, table_name)
	local file = assert(FILES[table_name], "unknown data file table " .. tostring(table_name))
	local dir = os.getenv("EXTRACTED_DIR")
	local handle = dir and dir ~= "" and io.open(dir .. "/" .. table_name .. ".json")
	if not handle then
		return dofile(src .. "/Data/" .. file .. ".lua")
	end
	local raw = handle:read("*a")
	handle:close()
	local value, _, err = require("dkjson").decode(raw)
	assert(value, err)
	if table_name == "master_mods" then
		-- `ModMaster.lua` keeps the lines of a modifier in its array part.
		for _, mod in ipairs(value) do
			for i, line in ipairs(mod.lines) do
				mod[i] = line
			end
			mod.lines = nil
		end
	end
	return value
end
