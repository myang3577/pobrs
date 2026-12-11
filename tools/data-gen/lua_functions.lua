-- Loads a Lua module of upstream with the source text of its functions in place of the functions.
-- A function becomes `{ lua_function = "function(v, o) return v > 0 end" }`, so that an exporter
-- can write it and the engine can run it.

local lua_functions = {}

local OPENERS = { ["function"] = true, ["if"] = true, ["do"] = true }

-- The position after the string, the comment, or the word at `pos`, and the word.
local function next_token(source, pos)
	local long_comment = source:match("^%-%-%[(=*)%[", pos)
	if long_comment then
		local _, stop = source:find("]" .. long_comment .. "]", pos, true)
		return assert(stop, "open comment") + 1
	end
	if source:find("^%-%-", pos) then
		return (source:find("\n", pos, true) or #source) + 1
	end
	local quote = source:match("^[\"']", pos)
	if quote then
		local stop = pos + 1
		while source:sub(stop, stop) ~= quote do
			stop = stop + (source:sub(stop, stop) == "\\" and 2 or 1)
			assert(stop <= #source, "open string")
		end
		return stop + 1
	end
	local word = source:match("^[%a_][%w_]*", pos)
	if word then
		return pos + #word, word
	end
	return pos + 1
end

-- The position after the `end` of the function at `pos`.
local function function_end(source, pos)
	local depth = 0
	while pos <= #source do
		local word
		pos, word = next_token(source, pos)
		if OPENERS[word] then
			depth = depth + 1
		elseif word == "end" then
			depth = depth - 1
			if depth == 0 then
				return pos
			end
		end
	end
	error("open function")
end

local function quoted_functions(source)
	local parts, pos = {}, 1
	while pos <= #source do
		local stop, word = next_token(source, pos)
		if word == "function" then
			stop = function_end(source, pos)
			local text = source:sub(pos, stop - 1)
			local name = text:match("^function%s+([%a_][%w_]*)")
			if name then
				-- `local function name(...)` becomes `local name = ...`.
				parts[#parts + 1] = name .. " = "
				text = text:gsub("^function%s+[%a_][%w_]*", "function")
			end
			parts[#parts + 1] = string.format("{ lua_function = %q }", text)
		else
			parts[#parts + 1] = source:sub(pos, stop - 1)
		end
		pos = stop
	end
	return table.concat(parts)
end

function lua_functions.load(path)
	local file = assert(io.open(path, "rb"))
	local source = file:read("*a")
	file:close()
	return assert(loadstring(quoted_functions(source), "@" .. path))()
end

return lua_functions
