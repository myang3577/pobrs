-- Headless golden snapshot capture script for PathOfBuilding (PoE 1) and PathOfBuilding-PoE2.
-- Run inside the official PoB Docker container with working directory `/pob/src`:
--   POB_GAME=poe1 POB_COMMIT=<sha> PARITY_IN_DIR=/in PARITY_OUT_DIR=/out luajit /tools/capture.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local in_dir = assert(os.getenv("PARITY_IN_DIR"), "PARITY_IN_DIR must be set")
local out_dir = assert(os.getenv("PARITY_OUT_DIR"), "PARITY_OUT_DIR must be set")

dofile("HeadlessWrapper.lua")

local lfs = require("lfs")

local function json_escape(str)
	return (str:gsub('[\\"\b\f\n\r\t]', {
		["\\"] = "\\\\",
		['"'] = '\\"',
		["\b"] = "\\b",
		["\f"] = "\\f",
		["\n"] = "\\n",
		["\r"] = "\\r",
		["\t"] = "\\t",
	}))
end

local function is_finite(num)
	return num == num and num ~= math.huge and num ~= -math.huge
end

local function encode_value(val)
	local t = type(val)
	if t == "boolean" then
		return val and "true" or "false"
	elseif t == "number" then
		if not is_finite(val) then
			return nil
		end
		if val == math.floor(val) and math.abs(val) < 1e15 then
			return string.format("%.1f", val)
		end
		return string.format("%.15g", val)
	elseif t == "string" then
		return '"' .. json_escape(val) .. '"'
	end
	return nil
end

local function encode_optional_str(val)
	if type(val) == "string" and val ~= "" then
		return '"' .. json_escape(val) .. '"'
	end
	return "null"
end

local function sorted_keys(tbl)
	local keys = {}
	for k in pairs(tbl) do
		if type(k) == "string" then
			keys[#keys + 1] = k
		end
	end
	table.sort(keys)
	return keys
end

local function capture_build(xml_path, build_id)
	local f = assert(io.open(xml_path, "r"))
	local xml_text = f:read("*a")
	f:close()

	loadBuildFromXML(xml_text, build_id)
	runCallback("OnFrame")

	local main_output = (build and build.calcsTab and build.calcsTab.mainOutput) or {}
	local tree_version = build and build.spec and build.spec.treeVersion or nil
	local class_name = build and build.spec and build.spec.curClassName or nil
	local ascendancy_name = build and build.spec and build.spec.curAscendClassName or nil
	local level = build and build.characterLevel or nil

	local out_lines = {
		"{",
		'  "build_id": "' .. json_escape(build_id) .. '",',
		'  "game": "' .. json_escape(game) .. '",',
		'  "upstream_commit": "' .. json_escape(upstream_commit) .. '",',
		'  "tree_version": ' .. encode_optional_str(tree_version) .. ",",
		'  "class_name": ' .. encode_optional_str(class_name) .. ",",
		'  "ascendancy_name": ' .. encode_optional_str(ascendancy_name) .. ",",
		'  "level": ' .. (type(level) == "number" and tostring(math.floor(level)) or "null") .. ",",
		'  "output": {',
	}

	local entries = {}
	for _, key in ipairs(sorted_keys(main_output)) do
		local encoded = encode_value(main_output[key])
		if encoded then
			entries[#entries + 1] = '    "' .. json_escape(key) .. '": ' .. encoded
		end
	end

	for i, line in ipairs(entries) do
		local suffix = (i < #entries) and "," or ""
		out_lines[#out_lines + 1] = line .. suffix
	end
	out_lines[#out_lines + 1] = "  }"
	out_lines[#out_lines + 1] = "}"

	local out_path = out_dir .. "/" .. build_id .. ".json"
	local out_f = assert(io.open(out_path, "w"))
	out_f:write(table.concat(out_lines, "\n") .. "\n")
	out_f:close()
	io.stderr:write(string.format("[capture:%s] %s -> %d scalar stats\n", game, build_id, #entries))
end

local xml_files = {}
for entry in lfs.dir(in_dir) do
	if entry:match("%.xml$") then
		xml_files[#xml_files + 1] = entry
	end
end
table.sort(xml_files)

for _, fname in ipairs(xml_files) do
	local build_id = fname:gsub("%.xml$", "")
	capture_build(in_dir .. "/" .. fname, build_id)
end
