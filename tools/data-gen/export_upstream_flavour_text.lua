-- Exports upstream `Data/FlavourText.lua` as JSON for `task data:parity`.
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_path = assert(os.getenv("FLAVOUR_TEXT_OUT"), "set FLAVOUR_TEXT_OUT")
local json = require("dkjson")

local raw = dofile(src .. "/Data/FlavourText.lua")
local projected = {}
for i, entry in ipairs(raw) do
	projected[i] = {
		id = entry.id,
		name = entry.name,
		origin = entry.origin,
		text = entry.text,
	}
end

local out = assert(io.open(out_path, "w"))
assert(out:write(json.encode(projected)))
assert(out:close())
