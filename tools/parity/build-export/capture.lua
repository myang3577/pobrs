-- Writes the in-game build planner files (`.build`) of PathOfBuilding-PoE2 for each build.
-- Run inside the PoB Docker container with working directory `/pob/src`:
--   PARITY_IN_DIR=/in PARITY_OUT_DIR=/out LUA_PATH="/tools/?.lua;..." luajit /tools/capture.lua
-- For each `<id>.xml`, it writes to `<id>/`:
--   selected.build: the sets and the text that the Import/Export tab selects after the load.
--   active.build: the active sets, with an author and a description.
--   loadouts/: the files of "Export All Loadouts".

local in_dir = assert(os.getenv("PARITY_IN_DIR"), "PARITY_IN_DIR must be set")
local out_dir = assert(os.getenv("PARITY_OUT_DIR"), "PARITY_OUT_DIR must be set")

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
	local metadata = importTab:GetBuildPlannerMetadata()
	local spec = build.treeTab.specList[importTab.exportSpecIndex]
	local base = BuildExportPoE2.BuildPath(metadata.name, spec and spec.treeVersion, dir .. "/loadouts/")
	local _, errors = BuildExportPoE2.WriteAllLoadouts(build, base, metadata)
	assert(#errors == 0, table.concat(errors, "\n"))
end

local failures = 0
for entry in lfs.dir(in_dir) do
	local id = entry:match("^(.*)%.xml$")
	if id then
		local ok, err = pcall(capture, in_dir .. "/" .. entry, out_dir .. "/" .. id)
		if not ok then
			failures = failures + 1
			io.stderr:write(string.format("[build-export] ERROR %s: %s\n", id, tostring(err)))
		end
	end
end
assert(failures == 0, string.format("capture failed for %d builds", failures))
