-- Writes the in-game build planner files (`.build`) of PathOfBuilding-PoE2 for each build.
-- Run inside the PoB Docker container with working directory `/pob/src`:
--   LUA_PATH="/tools/?.lua;..." luajit /tools/capture.lua <id>
-- For each `<id>.xml`, it writes to `<id>/`:
--   selected.build: the sets and the text that the Import/Export tab selects after the load.
--   active.build: the active sets, with an author and a description.
--   loadouts/: the files of "Export All Loadouts".

local id = assert(arg[1], "build ID must be set")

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

	lfs.mkdir(dir)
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

capture("/in/" .. id .. ".xml", "/out/" .. id)
