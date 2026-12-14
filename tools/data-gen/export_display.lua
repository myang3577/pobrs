-- Exports the display lists of upstream as JSON: the sidebar rows (`Modules/BuildDisplayStats.lua`)
-- and the sections of the Calcs tab (`Modules/CalcSections.lua`).
-- Run inside the pobrs-lua-parity Docker image (see export_display.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src DISPLAY_OUT=/out/display-poe1.json \
--     luajit /tools/export_display.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("DISPLAY_OUT"), "DISPLAY_OUT must be set")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local lua_functions = dofile(script_dir .. "/lua_functions.lua")
local str, num, sorted_string_keys = codec.str, codec.num, codec.sorted_string_keys

function copyTable(tbl)
	local copy = {}
	for key, value in pairs(tbl) do
		copy[key] = value
	end
	return copy
end
dofile(src .. "/Data/Global.lua")

-- Colors export by name, so that the UI can use its own palette. A color inside a text becomes a
-- `{color:<name>}` marker.
local COLOR_MARK = "{color:%s}"
local color_hex = colorCodes
colorCodes = setmetatable({}, {
	__index = function(_, name)
		assert(color_hex[name], "unknown color code " .. tostring(name))
		return COLOR_MARK:format(name)
	end,
})

-- `^7` is the normal text color.
local function marked_text(text)
	text = text:gsub("%^7", COLOR_MARK:format("NORMAL"))
	assert(not text:find("%^[%dx]"), "unknown color escape in " .. text)
	return text
end

local function color_name(value)
	return assert(value:match("^{color:(%u+)}$"), "not a color: " .. value)
end

local function read_file(path)
	local file = assert(io.open(path, "rb"))
	local text = file:read("*a")
	file:close()
	return text
end

-- Functions that read `data.misc` get the value in the text, as they run outside PoB.
local data_module = read_file(src .. "/Modules/Data.lua")
local function inline_misc(text)
	return (text:gsub("data%.misc%.(%a+)", function(name)
		return assert(data_module:match("\n\t" .. name .. " = (%d+),"), "unknown data.misc." .. name)
	end))
end

local encode

local function encode_list(list)
	local parts = {}
	for i, value in ipairs(list) do
		parts[i] = encode(value)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

function encode(value)
	local kind = type(value)
	if kind == "string" then
		return str(marked_text(value))
	elseif kind == "number" then
		return num(value)
	elseif kind == "boolean" then
		return tostring(value)
	elseif kind == "table" and value.lua_function then
		return '{"function":' .. str(inline_misc(value.lua_function)) .. "}"
	end
	assert(kind == "table", "cannot encode a " .. kind)
	return encode_list(value)
end

local function snake_case(key)
	return (key:gsub("(%l)(%u)", "%1_%2"):lower())
end

-- Fields that the app does not use: the layout of upstream, options that are off by default, and
-- the links from the sidebar to the breakdowns of the Calcs tab.
local UNUSED = {
	bgCol = true,
	compactValue = true,
	ignoredSections = true,
	modNames = true,
	pool = true,
	skipSideBarIndex = true,
	textSize = true,
}

-- The named fields of `tbl` as JSON members.
local function members(tbl)
	local parts, named = {}, {}
	for key, value in pairs(tbl) do
		if type(key) == "string" and not UNUSED[key] then
			named[key] = value
		end
	end
	for _, key in ipairs(sorted_string_keys(named)) do
		local value = named[key]
		if key == "color" then
			value = color_name(value)
		end
		parts[#parts + 1] = str(snake_case(key)) .. ":" .. encode(value)
	end
	return parts
end

local function object(parts)
	return "{" .. table.concat(parts, ",") .. "}"
end

local function map(list, encode_item)
	local parts = {}
	for i, item in ipairs(list) do
		parts[i] = encode_item(item)
	end
	return "[" .. table.concat(parts, ",") .. "]"
end

-- A line of the sidebar: a gap, a stat, a stat that only comparisons show, or a note.
local function encode_line(line)
	if next(line) == nil then
		return '"gap"'
	end
	local copy = copyTable(line)
	assert(not (copy.pc and copy.mod), "two value scales")
	copy.scale = copy.pc and "percent" or copy.mod and "modifier" or nil
	copy.pc, copy.mod, copy.hideStat = nil, nil, nil
	local kind = not line.stat and "note" or line.hideStat and "comparison" or "stat"
	return object({ str(kind) .. ":" .. object(members(copy)) })
end

local function encode_entry(entry)
	local copy = copyTable(entry)
	copy.gearOnly = entry.gearOnly == true
	if type(copy.modName) == "table" then
		copy.modNameIsList = true
	elseif type(copy.modName) == "string" then
		copy.modName = { copy.modName }
	end
	return object(members(copy))
end

local function encode_cell(cell)
	local copy = copyTable(cell)
	-- Upstream reads it from the entries only.
	copy.modType = nil
	local parts = members(copy)
	parts[#parts + 1] = '"entries":' .. map(cell, encode_entry)
	return object(parts)
end

local function encode_row(row)
	local copy = copyTable(row)
	local color, label = marked_text(row.label or ""):match("^({color:%u+})(.+)$")
	if color then
		copy.color, copy.label = color, label
	end
	local parts = members(copy)
	parts[#parts + 1] = '"cells":' .. map(row, encode_cell)
	return object(parts)
end

local function encode_sub_section(sub)
	local copy = copyTable(sub)
	-- Upstream does not read it here.
	copy.haveOutput = nil
	copy.data = nil
	for key, value in pairs(sub.data) do
		if type(key) == "string" then
			copy[key] = value
		end
	end
	local parts = members(copy)
	parts[#parts + 1] = '"rows":' .. map(sub.data, encode_row)
	return object(parts)
end

local function encode_section(section)
	local width, id, group, color, sub_sections, update = unpack(section, 1, 6)
	assert(update == nil, "section " .. id .. " has an update function")
	return object({
		'"id":' .. str(id),
		'"width":' .. num(width),
		'"group":' .. num(group),
		'"color":' .. str(color_name(color)),
		'"sub_sections":' .. map(sub_sections, encode_sub_section),
	})
end

local stats = lua_functions.load(src .. "/Modules/BuildDisplayStats.lua")
local sections = dofile(src .. "/Modules/CalcSections.lua")
assert(#stats.displayStats > 0 and #stats.minionDisplayStats > 0 and #sections > 0, "empty display list")
assert(#stats.extraSaveStats > 0, "no extra save stats")

local out = assert(io.open(out_path, "wb"))
out:write(object({
	'"game":' .. str(game),
	'"upstream_commit":' .. str(upstream_commit),
	'"sidebar":' .. map(stats.displayStats, encode_line),
	'"minion_sidebar":' .. map(stats.minionDisplayStats, encode_line),
	'"extra_save_stats":' .. map(stats.extraSaveStats, str),
	'"calc_sections":' .. map(sections, encode_section),
}))
out:close()
io.stderr:write(
	string.format(
		"sidebar=%d minion_sidebar=%d calc_sections=%d\n",
		#stats.displayStats,
		#stats.minionDisplayStats,
		#sections
	)
)
