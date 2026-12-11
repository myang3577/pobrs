-- JSON text of the golden files.
local json = {}

function json.escape(str)
	return (str:gsub('[\\"%z\001-\031]', function(ch)
		local named = {
			["\\"] = "\\\\",
			['"'] = '\\"',
			["\b"] = "\\b",
			["\f"] = "\\f",
			["\n"] = "\\n",
			["\r"] = "\\r",
			["\t"] = "\\t",
		}
		return named[ch] or string.format("\\u%04x", string.byte(ch))
	end))
end

local function is_finite(num)
	return num == num and num ~= math.huge and num ~= -math.huge
end

--- Encodes a scalar. Other values return nil and the reason.
function json.encode_value(val)
	local t = type(val)
	if t == "boolean" then
		return val and "true" or "false"
	elseif t == "number" then
		if not is_finite(val) then
			return nil, "non_finite"
		end
		if val == math.floor(val) and math.abs(val) < 1e15 then
			return string.format("%.1f", val)
		end
		return string.format("%.17g", val)
	elseif t == "string" then
		return '"' .. json.escape(val) .. '"'
	end
	return nil, t
end

function json.encode_optional_str(val)
	if type(val) == "string" and val ~= "" then
		return '"' .. json.escape(val) .. '"'
	end
	return "null"
end

--- Returns the string keys of a table in sorted order.
function json.sorted_keys(tbl)
	local keys = {}
	for k in pairs(tbl) do
		if type(k) == "string" then
			keys[#keys + 1] = k
		end
	end
	table.sort(keys)
	return keys
end

return json
