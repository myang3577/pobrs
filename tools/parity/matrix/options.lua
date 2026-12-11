-- Configuration options of `Modules/ConfigOptions.lua`.
local base_build = require("matrix.base_build")

local options = {}

--- Value of a numeric option. No option has it as its default.
local NUMBER = 7

local function attribute(text)
	return (base_build.escape(text):gsub('"', "&quot;"))
end

local function input(var, kind, value)
	return string.format('<Input name="%s" %s="%s"/>', attribute(var), kind, attribute(tostring(value)))
end

local function list_of(value)
	if value == nil then
		return {}
	end
	return type(value) == "table" and value or { value }
end

local function joined(a, b)
	local result = {}
	for _, list in ipairs({ a, b }) do
		for _, value in ipairs(list) do
			result[#result + 1] = value
		end
	end
	return result
end

--- Returns `{ id, var, xml, off }` for every value of an option that is not its default. `off` is
--- the input of a build that already has the value.
local function values(option)
	local var = option.var
	if option.type == "check" then
		return { { id = var, xml = input(var, "boolean", "true"), off = input(var, "boolean", "false") } }
	elseif option.type == "list" then
		local result = {}
		for index, entry in ipairs(option.list) do
			if index ~= (option.defaultIndex or 1) then
				local kind = type(entry.val) == "number" and "number" or "string"
				result[#result + 1] = { id = var .. "=" .. tostring(entry.val), xml = input(var, kind, entry.val) }
			end
		end
		return result
	elseif option.type == "text" then
		return {}
	end
	return { { id = var, xml = input(var, "number", NUMBER) } }
end

--- Returns every option: `{ var, values, gates, parent }`.
function options.all()
	local result, seen = {}, {}
	for _, option in ipairs(LoadModule("Modules/ConfigOptions")) do
		if option.var and not seen[option.var] then
			seen[option.var] = true
			result[#result + 1] = {
				var = option.var,
				values = values(option),
				parent = list_of(option.ifOption)[1],
				skills = list_of(option.ifSkill),
				gates = {
					conditions = list_of(option.ifCond),
					enemy_conditions = list_of(option.ifEnemyCond),
					enemy_multipliers = list_of(option.ifEnemyMult),
					mods = joined(list_of(option.ifMod), list_of(option.ifFlag)),
					multipliers = list_of(option.ifMult),
					stats = list_of(option.ifStat),
				},
			}
		end
	end
	return result
end

return options
