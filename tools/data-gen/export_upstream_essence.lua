-- Exports upstream `Data/Essence.lua` projected to `{ name, mods }` as JSON for `task data:parity`.
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_path = assert(os.getenv("ESSENCE_OUT"), "set ESSENCE_OUT")
local json = require("dkjson")

local raw = dofile(src .. "/Data/Essence.lua")
local projected = setmetatable({}, { __jsontype = "object" })
for id, entry in pairs(raw) do
	local mods = setmetatable({}, { __jsontype = "object" })
	for item_type, mod_id in pairs(entry.mods or {}) do
		mods[item_type] = mod_id
	end
	projected[id] = {
		name = entry.name,
		mods = mods,
	}
end

local out = assert(io.open(out_path, "w"))
assert(out:write(json.encode(projected)))
assert(out:close())
