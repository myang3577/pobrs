-- Writes the in-game build planner files (`.build`) of PathOfBuilding-PoE2 for one build.
-- Run inside the PoB Docker container with working directory `/pob/src`:
--   LUA_PATH="/tools/?.lua;..." luajit /tools/capture.lua <build xml> <case>
-- It writes to `/out/<case>/`:
--   selected.build: the sets and the text that the Import/Export tab selects after the load.
--   active.build: the active sets, with an author and a description.
--   loadouts/: the files of "Export All Loadouts".
--   error.txt: in place of the files, the error when upstream fails on the build.

local xml_path = assert(arg[1], "build XML must be set")
local case = assert(arg[2], "case must be set")

dofile("HeadlessWrapper.lua")

local lfs = require("lfs")
local BuildExportPoE2 = LoadModule("Modules/BuildExportPoE2")

local function write(path, text)
	local file = assert(io.open(path, "w"))
	file:write(text)
	file:close()
end

local function export(path, metadata, selection)
	local text = assert(BuildExportPoE2.Export(build, metadata, selection))
	write(path, text)
end

local function capture(xml_path, dir)
	local file = assert(io.open(xml_path, "r"))
	loadBuildFromXML(file:read("*a"), "capture")
	file:close()
	runCallback("OnFrame")

	local importTab = build.importTab
	export(dir .. "/selected.build", importTab:GetBuildPlannerMetadata(), {
		specIndex = importTab.exportSpecIndex,
		skillSetId = importTab.exportSkillSetId,
		itemSetId = importTab.exportItemSetId,
	})
	export(dir .. "/active.build", {
		name = "Active Sets",
		author = "Exile",
		description = "First line\n{Second} line",
		useGeneratedItemText = true,
	}, {
		specIndex = build.treeTab.activeSpec,
		skillSetId = build.skillsTab.activeSkillSetId,
		itemSetId = build.itemsTab.activeItemSetId,
	})

	lfs.mkdir(dir .. "/loadouts")
	local loadouts = BuildExportPoE2.GetLoadouts(build)
	if #loadouts == 0 then return end
	local metadata = importTab:GetBuildPlannerMetadata()
	local spec = build.treeTab.specList[importTab.exportSpecIndex]
	local base = BuildExportPoE2.BuildPath(metadata.name, spec and spec.treeVersion, dir .. "/loadouts/")
	local _, errors = BuildExportPoE2.WriteAllLoadouts(build, base, metadata, loadouts)
	assert(#errors == 0, table.concat(errors, "\n"))
end

local dir = "/out/" .. case
lfs.mkdir(dir)
local ok, err = xpcall(capture, debug.traceback, xml_path, dir)
if not ok then
	-- Keep no file of a build that upstream fails on.
	local loadouts = dir .. "/loadouts"
	if lfs.attributes(loadouts) then
		for name in lfs.dir(loadouts) do
			if name:match("%.build$") then os.remove(loadouts .. "/" .. name) end
		end
		lfs.rmdir(loadouts)
	end
	os.remove(dir .. "/selected.build")
	os.remove(dir .. "/active.build")
	write(dir .. "/error.txt", tostring(err) .. "\n")
end
