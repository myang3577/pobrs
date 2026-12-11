-- Writes the unique items of upstream PoB as a JSON array.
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
			}
		else
			skipped = skipped + 1
		end
	end
end
assert(#data.uniques.generated > 0, "upstream generated no uniques")

local file = assert(io.open(out_path, "w"))
file:write(json.encode(uniques, { keyorder = { "name", "base_name", "item_type", "raw" } }), "\n")
file:close()
io.stderr:write(string.format("uniques=%d without_base=%d\n", #uniques, skipped))
