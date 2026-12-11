-- Writes the files of the effect matrix.
local json = require("json")

local output = {}

local function write(path, lines)
	local file = assert(io.open(path, "wb"))
	file:write(table.concat(lines, "\n"), "\n")
	file:close()
end

local function quote(text)
	return '"' .. json.escape(text) .. '"'
end

--- Encodes a table of encoded values with sorted keys.
local function object(values)
	local fields = {}
	for _, key in ipairs(json.sorted_keys(values)) do
		fields[#fields + 1] = quote(key) .. ":" .. values[key]
	end
	return "{" .. table.concat(fields, ",") .. "}"
end

local function quoted(values)
	local result = {}
	for key, value in pairs(values) do
		result[key] = quote(value)
	end
	return result
end

--- Writes the output of a base build.
function output.write_base(path, commit, flat)
	local lines = { "{", '"upstream_commit": ' .. quote(commit) .. ",", '"output": {' }
	local keys = json.sorted_keys(flat)
	for index, key in ipairs(keys) do
		lines[#lines + 1] = quote(key) .. ": " .. flat[key] .. (index < #keys and "," or "")
	end
	lines[#lines + 1] = "}}"
	write(path, lines)
end

--- Writes the cases and their output values in ID order, one case per line.
function output.write_cases(cases_path, golden_path, cases)
	table.sort(cases, function(a, b)
		return a.id < b.id
	end)
	local inputs, values = {}, {}
	for index, case in ipairs(cases) do
		assert(index == 1 or cases[index - 1].id ~= case.id, "repeated case " .. case.id)
		inputs[index] = string.format(
			'{"id":%s,"base":%s,%s"set":%s}',
			quote(case.id),
			quote(case.base),
			case.line and ('"line":' .. quote(case.line) .. ",") or "",
			object(quoted(case.set))
		)
		values[index] = string.format('{"id":%s,"output":%s}', quote(case.id), object(case.delta))
	end
	write(cases_path, inputs)
	write(golden_path, values)
end

--- Writes one ID per line in order.
function output.write_ids(path, ids)
	table.sort(ids)
	write(path, ids)
end

return output
