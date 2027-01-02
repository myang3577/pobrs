-- Evaluates a build XML and flattens its output.
local json = require("json")

local evaluate = {}

--- Nested tables of `mainOutput` that a case compares.
local NESTED = { "MainHand", "Minion", "OffHand" }

-- Nine significant digits exceed the comparison tolerance and keep the files small.
local function encode(value)
	if type(value) == "number" then
		if value ~= value or value == math.huge or value == -math.huge then
			return nil
		end
		return string.format("%.9g", value == 0 and 0 or value)
	end
	return (json.encode_value(value))
end

local function flatten(output)
	local flat = {}
	for key, value in pairs(output) do
		if type(key) == "string" then
			flat[key] = encode(value)
		end
	end
	for _, name in ipairs(NESTED) do
		if type(output[name]) == "table" then
			for key, value in pairs(output[name]) do
				if type(key) == "string" then
					flat[name .. "." .. key] = encode(value)
				end
			end
		end
	end
	return flat
end

local function load(xml)
	loadBuildFromXML(xml, "matrix")
	runCallback("OnFrame")
	assert(not launch.promptMsg, launch.promptMsg)
end

--- Returns the flat output of an environment, and `true` when upstream disables its main skill.
local function read(env)
	assert(env and env.player.output, "the build has no output")
	local skill = env.player.mainSkill
	local flags = skill.skillFlags or skill.activeEffect.statSet.skillFlags
	return flatten(env.player.output), flags.disable == true
end

--- Loads the passive trees of a build XML. Call it before the forks, so that no build has to load
--- them.
function evaluate.load_trees(xml)
	local main = launch.main
	for version in xml:gmatch('treeVersion="([^"]+)"') do
		main:LoadTree(version)
	end
	-- This call also sets the jewel radii, and a new process starts with those of the latest tree.
	main:LoadTree(latestTreeVersion)
end

--- Loads a build and reads its output. Call it once per process.
function evaluate.run(xml)
	load(xml)
	return read(build.calcsTab.mainEnv)
end

--- Loads a build, and calls `visit(index, flat, disabled)` for the output with each modifier line.
--- It calculates all lines in one process, so a line can change the output of the lines after it.
--- Use it only to select a placement.
function evaluate.screen(xml, lines, visit)
	load(xml)
	local config = build.configTab
	local blocks = config.configSets[config.activeConfigSetId].customModsList
	local block = { title = "Screen", enabled = true, text = "" }
	table.insert(blocks, block)
	for index, line in ipairs(lines) do
		block.text = line
		config:BuildModList()
		for _, node in pairs(build.spec.nodes) do
			node.finalModList = node.modList
		end
		visit(index, read(build.calcsTab.calcs.buildOutput(build, "MAIN")))
	end
end

--- Sections of a build file that a region can replace, in the order in which upstream loads them.
local SECTIONS = { "Config", "Items", "Skills", "Tree" }

local function section_text(xml, name)
	return assert(xml:match("<" .. name .. "[ >].*</" .. name .. ">"), "the build has no section " .. name)
end

--- Loads the sections of a build that differ from `loaded`. Returns the flat output.
local function reload(xml, loaded)
	for _, name in ipairs(SECTIONS) do
		local text = section_text(xml, name)
		if text ~= loaded[name] then
			if name == "Config" then
				-- The controls of the tab keep the state that a boss skill option gives them.
				build.configTab = new("ConfigTab"):ConfigTab(build)
				build.savers.Config = build.configTab
				build.configTab:BuildModList()
			elseif name == "Items" then
				build.itemsTab.items = {}
				build.itemsTab.itemOrderList = {}
			end
			assert(not build.savers[name]:Load(common.xml.ParseXML(text)[1], "matrix"), launch.promptMsg)
			loaded[name] = text
		end
	end
	for _, saver in pairs(build.savers) do
		if saver.PostLoad then
			saver:PostLoad()
		end
	end
	if build.skillsTab.UpdateSocketGroups then
		build.skillsTab:UpdateSocketGroups()
	end
	wipeGlobalCache()
	return (read(build.calcsTab.calcs.buildOutput(build, "MAIN")))
end

--- Returns a function that calculates a build XML and returns its flat output. Only the first build
--- is a full load, so the next ones are faster. A build can change the output of the builds after
--- it. Use it only to find the changes that need a build of their own.
function evaluate.reloader()
	local loaded
	return function(xml)
		-- After an error, the next build is a full load.
		local sections = loaded
		loaded = nil
		local flat
		if sections then
			flat = reload(xml, sections)
		else
			flat = evaluate.run(xml)
			sections = {}
			for _, name in ipairs(SECTIONS) do
				sections[name] = section_text(xml, name)
			end
		end
		loaded = sections
		return flat
	end
end

--- Returns the `key\tvalue` lines of the values that differ from a flat output. A value that is gone
--- is `null`.
function evaluate.delta(flat, base)
	local lines = {}
	for key, value in pairs(flat) do
		if base[key] ~= value then
			lines[#lines + 1] = key .. "\t" .. value
		end
	end
	for key in pairs(base) do
		if flat[key] == nil then
			lines[#lines + 1] = key .. "\tnull"
		end
	end
	table.sort(lines)
	return lines
end

return evaluate
