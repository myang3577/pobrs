-- Exports upstream `Data/Costs.lua` as JSON for `task data:parity`.
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_path = assert(os.getenv("COSTS_OUT"), "set COSTS_OUT")
local json = require("dkjson")

local raw = dofile(src .. "/Data/Costs.lua")
local projected = {}
for i, cost in ipairs(raw) do
	projected[i] = {
		resource = cost.Resource,
		text = cost.ResourceString,
		divisor = cost.Divisor,
	}
end

local out = assert(io.open(out_path, "w"))
assert(out:write(json.encode(projected)))
assert(out:close())
