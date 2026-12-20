-- The JSON writers of the game data export: each returns the JSON text of a Lua value. Returns a
-- function `(codec) -> helpers`, with the string and number writers of `stat_map_codec.lua`.

return function(codec)
	local str, num = codec.str, codec.num

	local function opt(val, fmt)
		return val == nil and "null" or fmt(val)
	end

	local function array(items, fmt)
		local parts = {}
		for i, item in ipairs(items) do
			parts[i] = fmt(item)
		end
		return "[" .. table.concat(parts, ",") .. "]"
	end

	-- `fields` is an ordered list of `{ key, encoded_value }` pairs.
	local function obj(fields)
		local parts = {}
		for _, field in ipairs(fields) do
			-- A `nil` encoded value omits the field.
			if field[2] ~= nil then
				parts[#parts + 1] = str(field[1]) .. ":" .. field[2]
			end
		end
		return "{" .. table.concat(parts, ",") .. "}"
	end

	local function sorted_keys(tbl, keep)
		local keys = {}
		for key, value in pairs(tbl or {}) do
			if keep(key, value) then
				keys[#keys + 1] = key
			end
		end
		table.sort(keys)
		return keys
	end

	local function is_numeric_key(key)
		return type(key) == "number"
	end

	local function is_string_key(key)
		return type(key) == "string"
	end

	local function true_keys(tbl)
		return sorted_keys(tbl, function(_, value)
			return value == true
		end)
	end

	local function string_list(val)
		if val == nil then
			return {}
		elseif type(val) == "string" then
			return { val }
		end
		return val
	end

	local function number_map(tbl)
		local fields = {}
		for _, key in ipairs(sorted_keys(tbl, is_string_key)) do
			fields[#fields + 1] = { key, num(tbl[key]) }
		end
		return obj(fields)
	end

	local function string_map(tbl)
		local fields = {}
		for _, key in ipairs(sorted_keys(tbl, is_string_key)) do
			fields[#fields + 1] = { key, str(tbl[key]) }
		end
		return obj(fields)
	end

	local function list_dir(dir)
		local names = {}
		local pipe = assert(io.popen('ls "' .. dir .. '"'))
		for name in pipe:lines() do
			local base = name:match("^(.+)%.lua$")
			if base then
				names[#names + 1] = base
			end
		end
		pipe:close()
		table.sort(names)
		return names
	end

	return {
		opt = opt,
		array = array,
		obj = obj,
		sorted_keys = sorted_keys,
		is_numeric_key = is_numeric_key,
		is_string_key = is_string_key,
		true_keys = true_keys,
		string_list = string_list,
		number_map = number_map,
		string_map = string_map,
		list_dir = list_dir,
	}
end
