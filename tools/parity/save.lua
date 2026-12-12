-- Loads each build of PARITY_IN_DIR with upstream and writes the file that a save of it writes
-- (`buildMode:SaveDB`) to PARITY_OUT_DIR. Run inside the PoB Docker container, as capture.lua.

local in_dir = assert(os.getenv("PARITY_IN_DIR"), "PARITY_IN_DIR must be set")
local out_dir = assert(os.getenv("PARITY_OUT_DIR"), "PARITY_OUT_DIR must be set")

dofile("HeadlessWrapper.lua")

-- Timeless jewel tables are compressed; the calculation reads them as capture.lua does.
require("inflate")()

local lfs = require("lfs")
local process = require("matrix.process")

-- Builds that save at the same time.
local JOBS = 4

local names = {}
for entry in lfs.dir(in_dir) do
	if entry:match("%.xml$") then
		names[#names + 1] = entry
	end
end
table.sort(names)

-- Upstream keeps state between builds, so each build saves in its own copy of a process that has
-- not loaded a build.
local _, failed = process.map(names, JOBS, function(name)
	local f = assert(io.open(in_dir .. "/" .. name, "r"))
	local xml_text = f:read("*a")
	f:close()
	loadBuildFromXML(xml_text, name)
	runCallback("OnFrame")
	local saved = assert(build:SaveDB(name), "the save failed")
	local out = assert(io.open(out_dir .. "/" .. name, "w"))
	out:write(saved)
	out:close()
	return ""
end)
local failures = 0
for index, err in pairs(failed) do
	failures = failures + 1
	io.stderr:write(string.format("[save] ERROR %s: %s\n", names[index], err))
end
if failures > 0 then
	error(string.format("the save failed for %d/%d builds", failures, #names))
end
