-- Writes the unique items and the rare item templates of upstream PoB as JSON.
-- Upstream builds some uniques in code (`Data/Uniques/Special`), so this script loads the whole
-- application and reads the final `data.uniques` table.
-- Run inside the pobrs-lua-parity Docker image with working directory `/pob/src` (see
-- export_game_data.sh):
--   UNIQUES_OUT=/out/uniques.json luajit /tools/export_uniques.lua

local out_path = assert(os.getenv("UNIQUES_OUT"), "UNIQUES_OUT must be set")

dofile("HeadlessWrapper.lua")

local json = require("dkjson")

local types = {}
for type_name in pairs(data.uniques) do
	types[#types + 1] = type_name
end
table.sort(types)

-- The item text without blank lines and outer spaces, which `Item:ParseRaw` also removes. The base
-- of the default variant is the line after the title, and the bases of all variants follow it.
local function item_text(raw, item, base_name)
	local title, bases, body = nil, {}, {}
	for line in raw:gmatch("[^\r\n]+") do
		line = line:match("^%s*(.-)%s*$")
		local text = line:gsub("{[^}]*}", "")
		if line == "" or line:match("^Rarity: ") or line:match("^Item Class: ") then
			-- The header lines are not part of the text, except the rarity, which is written below.
		elseif not title then
			-- `Item` converts its text in the same way.
			title = sanitiseText(line)
		elseif not item.baseLines[text] then
			body[#body + 1] = line
		elseif text ~= line then
			bases[#bases + 1] = line
		end
	end
	local lines = { "Rarity: UNIQUE", title, base_name }
	for _, list in ipairs({ bases, body }) do
		for _, line in ipairs(list) do
			lines[#lines + 1] = line
		end
	end
	return table.concat(lines, "\n")
end

local uniques, skipped = {}, 0
for _, type_name in ipairs(types) do
	for _, raw in ipairs(data.uniques[type_name]) do
		local item = new("Item"):Item(raw, "UNIQUE", true)
		-- `Main.lua` also drops a unique whose base is not known.
		if item.base then
			-- PoE 2 bases have names that differ from their keys.
			local base_name = item.base.name or item.baseName
			uniques[#uniques + 1] = {
				name = item.title,
				base_name = base_name,
				item_type = item.base.type,
				raw = item_text(raw, item, base_name),
				league = item.league,
				source = item.source,
				req_level = item.requirements.level or 0,
				req_str = item.requirements.strMod,
				req_dex = item.requirements.dexMod,
				req_int = item.requirements.intMod,
			}
		else
			skipped = skipped + 1
		end
	end
end
assert(#data.uniques.generated > 0, "upstream generated no uniques")

-- The rare item templates with their modifier lines (`Main.lua`, `loadItemDBs`).
local rares = {}
for _, raw in ipairs(data.rares) do
	local item = new("Item"):Item(raw, "RARE", true)
	if item.base then
		if item.crafted then
			if item.base.implicit and #item.implicitModLines == 0 then
				for line in item.base.implicit:gmatch("[^\n]+") do
					item.implicitModLines[#item.implicitModLines + 1] = { line = line, modTags = {} }
				end
			end
			item:Craft()
		end
		rares[#rares + 1] = {
			-- A magic item has no title.
			name = item.title or item.name,
			base_name = item.base.name or item.baseName,
			item_type = item.base.type,
			raw = item:BuildRaw(),
		}
	end
end
assert(#rares > 0, "upstream has no rare item templates")

-- The Viscera items of PoE 1 (`Main.lua`, `loadItemDBs`), from `Data/Viscera.lua` or its table
-- extracted from the game files.
local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local viscera = {}
local viscera_items = data.viscera and dofile(script_dir .. "/load_data_file.lua")(".", "viscera") or {}
for _, raw in ipairs(viscera_items) do
	local item = new("Item"):Item(raw, "NORMAL", true)
	if item.base then
		item:BuildAndParseRaw()
		viscera[#viscera + 1] = {
			name = item.title or item.name,
			base_name = item.base.name or item.baseName,
			item_type = item.base.type,
			raw = item:BuildRaw(),
		}
	end
end

-- The Foulborn modifier that each modifier of a unique can become (`Item.lua`, `mutatedLines`).
local foulborn = {}
for title, map in pairs(data.foulbornMap or {}) do
	-- Upstream does not offer this one, because it changes the radius of the jewel.
	if title ~= "Might of the Meek" then
		for original_id, mutated_id in pairs(map) do
			local original = assert(data.itemMods.ItemExclusive[original_id], original_id)
			local mutated = assert(data.itemMods.Foulborn[mutated_id], mutated_id)
			local entry = { unique = title, id = mutated_id, original = {}, mutated = {} }
			for index, line in ipairs(original) do
				entry.original[index] = line
			end
			for index, line in ipairs(mutated) do
				entry.mutated[index] = line
			end
			foulborn[#foulborn + 1] = entry
		end
	end
end
table.sort(foulborn, function(a, b)
	return a.unique .. "\0" .. a.id < b.unique .. "\0" .. b.id
end)
for _, entry in ipairs(foulborn) do
	entry.id = nil
end

local file = assert(io.open(out_path, "w"))
local templates = { uniques = uniques, rares = rares, viscera = viscera, foulborn = foulborn }
file:write(json.encode(templates, { keyorder = { "name", "base_name", "item_type", "raw" } }), "\n")
file:close()
io.stderr:write(
	string.format("uniques=%d without_base=%d rares=%d viscera=%d\n", #uniques, skipped, #rares, #viscera)
)
