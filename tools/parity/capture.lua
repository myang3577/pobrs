-- Headless golden snapshot capture script for PathOfBuilding (PoE 1) and PathOfBuilding-PoE2.
-- Run inside the official PoB Docker container with working directory `/pob/src`:
--   POB_GAME=poe1 POB_COMMIT=<sha> PARITY_IN_DIR=/in PARITY_OUT_DIR=/out \
--     LUA_PATH="/tools/?.lua;..." luajit /tools/capture.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local in_dir = assert(os.getenv("PARITY_IN_DIR"), "PARITY_IN_DIR must be set")
local out_dir = assert(os.getenv("PARITY_OUT_DIR"), "PARITY_OUT_DIR must be set")

dofile("HeadlessWrapper.lua")

require("inflate")()

local lfs = require("lfs")
local json = require("json")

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
		'  "build_id": "' .. json.escape(build_id) .. '",',
		'  "game": "' .. json.escape(game) .. '",',
		'  "upstream_commit": "' .. json.escape(upstream_commit) .. '",',
		'  "tree_version": ' .. json.encode_optional_str(tree_version) .. ",",
		'  "class_name": ' .. json.encode_optional_str(class_name) .. ",",
		'  "ascendancy_name": ' .. json.encode_optional_str(ascendancy_name) .. ",",
		'  "level": ' .. (type(level) == "number" and tostring(math.floor(level)) or "null") .. ",",
		'  "output": {',
	}

	local entries = {}
	local non_finite_count = 0
	for _, key in ipairs(json.sorted_keys(main_output)) do
		local encoded, skip_reason = json.encode_value(main_output[key])
		if encoded then
			entries[#entries + 1] = '    "' .. json.escape(key) .. '": ' .. encoded
		elseif skip_reason == "non_finite" then
			non_finite_count = non_finite_count + 1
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
	io.stderr:write(
		string.format(
			"[capture:%s] %s -> %d scalar stats (%d non-finite skipped)\n",
			game,
			build_id,
			#entries,
			non_finite_count
		)
	)
end

local xml_files = {}
for entry in lfs.dir(in_dir) do
	if entry:match("%.xml$") then
		xml_files[#xml_files + 1] = entry
	end
end
table.sort(xml_files)

local failures = 0
for _, fname in ipairs(xml_files) do
	local build_id = fname:gsub("%.xml$", "")
	local ok, err = pcall(capture_build, in_dir .. "/" .. fname, build_id)
	if not ok then
		failures = failures + 1
		io.stderr:write(string.format("[capture:%s] ERROR %s: %s\n", game, build_id, tostring(err)))
	end
end

if failures > 0 then
	error(string.format("capture failed for %d/%d builds", failures, #xml_files))
end
