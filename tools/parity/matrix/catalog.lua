-- Game data that the cases come from. It loads an upstream build, so it runs in its own process.
local dkjson = require("dkjson")
local gems = require("matrix.gems")
local items = require("matrix.items")
local mod_lines = require("matrix.mod_lines")
local options = require("matrix.options")
local passives = require("matrix.passives")
local process = require("matrix.process")

local catalog = {}

--- Weapon type of each base build.
local function base_weapons(bases)
	local types = {}
	for _, name in ipairs(bases.names) do
		local raw = bases[name].regions["Weapon 1"]:match("<Item[^>]*>(.-)</Item>")
		types[name] = new("Item"):Item(raw).base.type
	end
	return types
end

--- Returns the catalog as plain tables.
function catalog.load(bases)
	local text = process.call(function()
		newBuild()
		return dkjson.encode({
			base_weapons = base_weapons(bases),
			bases = items.bases(),
			gems = gems.all(),
			lines = mod_lines.all(),
			options = options.all(),
			passives = passives.all(),
			runes = items.runes(),
			shields = gems.shields(),
			uniques = items.uniques(),
			weapons = gems.weapons(),
		})
	end)
	return assert(dkjson.decode(text))
end

return catalog
