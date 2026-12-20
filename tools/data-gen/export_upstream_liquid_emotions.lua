-- Exports upstream `Data/LiquidEmotions.lua` projected to `{ name, radiusJewel, mods }` as JSON
-- for `task data:parity`.
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_path = assert(os.getenv("LIQUID_EMOTIONS_OUT"), "set LIQUID_EMOTIONS_OUT")
local json = require("dkjson")

local JEWEL_BASES = { "Ruby", "Sapphire", "Emerald", "Diamond" }
local raw = dofile(src .. "/Data/LiquidEmotions.lua")
local projected = setmetatable({}, { __jsontype = "object" })
for id, entry in pairs(raw) do
	local mods = setmetatable({}, { __jsontype = "object" })
	for _, color in ipairs(JEWEL_BASES) do
		local by_affix = setmetatable({}, { __jsontype = "object" })
		for affix_type, mod_id in pairs((entry.mods or {})[color] or {}) do
			by_affix[affix_type] = mod_id
		end
		mods[color] = by_affix
	end
	projected[id] = {
		name = entry.name,
		radiusJewel = entry.radiusJewel or false,
		mods = mods,
	}
end

local out = assert(io.open(out_path, "w"))
assert(out:write(json.encode(projected)))
assert(out:close())
