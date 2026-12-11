-- Writes the files of the variations.
local json = require("json")

local output = {}

local function write(path, lines)
	local file = assert(io.open(path, "wb"))
	file:write(table.concat(lines, "\n"), #lines > 0 and "\n" or "")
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

local function by_id(cases)
	table.sort(cases, function(a, b)
		return a.id < b.id
	end)
	for index = 2, #cases do
		assert(cases[index - 1].id ~= cases[index].id, "repeated case " .. cases[index].id)
	end
	return cases
end

--- Writes the cases: the base and the edits of each case, in ID order.
function output.write_cases(path, cases)
	local lines = {}
	for index, case in ipairs(by_id(cases)) do
		local list = {}
		for i, edit in ipairs(case.edits) do
			list[i] = string.format('{"find":%s,"replace":%s}', quote(edit.find), quote(edit.replace))
		end
		lines[index] = string.format(
			'{"id":%s,"base":%s,"edits":[%s]}',
			quote(case.id),
			quote(case.base),
			table.concat(list, ",")
		)
	end
	write(path, lines)
end

--- Writes the upstream values of each case that differ from its base, in ID order. `case.delta` has
--- `key\tvalue` lines.
function output.write_golden(path, cases)
	local lines = {}
	for index, case in ipairs(by_id(cases)) do
		local values = {}
		for _, line in ipairs(case.delta) do
			local key, value = line:match("^([^\t]+)\t(.*)$")
			values[key] = value
		end
		lines[index] = string.format('{"id":%s,"output":%s}', quote(case.id), object(values))
	end
	write(path, lines)
end

--- Writes the upstream values of the bases in `used`, in name order.
function output.write_bases(path, commit, used, scans)
	local names = {}
	for name in pairs(used) do
		names[#names + 1] = name
	end
	table.sort(names)
	local lines = {}
	for index, name in ipairs(names) do
		lines[index] = string.format(
			'{"base":%s,"upstream_commit":%s,"output":%s}',
			quote(name),
			quote(commit),
			object(scans[name].flat)
		)
	end
	write(path, lines)
end

return output
