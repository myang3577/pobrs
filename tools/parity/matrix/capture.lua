-- Captures the effect matrix of a game. Run it in the PoB Docker container, see capture_matrix.sh.
local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local dir = assert(os.getenv("MATRIX_DIR"), "MATRIX_DIR must be set")
local jobs = assert(tonumber(os.getenv("MATRIX_JOBS")), "MATRIX_JOBS must be set to a number")
local mode = assert(os.getenv("MATRIX_MODE"), "MATRIX_MODE must be set to replay or search")

dofile("HeadlessWrapper.lua")

require("inflate")()

local base_build = require("matrix.base_build")
local case_builder = require("matrix.cases")
local catalog = require("matrix.catalog")
local output = require("matrix.output")
local replay = require("matrix.replay")
local search = require("matrix.search")

local ALL_KINDS = { "bases", "config", "mods", "skills", "tree", "uniques" }

--- Kinds to capture: those of `MATRIX_KINDS`, or all when it is empty.
local function selected_kinds()
	local known = {}
	for _, kind in ipairs(ALL_KINDS) do
		known[kind] = true
	end
	local kinds = {}
	for kind in (os.getenv("MATRIX_KINDS") or ""):gmatch("%S+") do
		assert(known[kind], "unknown kind " .. kind)
		kinds[#kinds + 1] = kind
	end
	return #kinds > 0 and kinds or ALL_KINDS
end

local KINDS = selected_kinds()

--- Item ID of each slot of the base builds.
local function slot_ids(text)
	local ids = {}
	for name, id in text:gmatch('<Slot name="([^"]+)" itemId="(%d+)"') do
		ids[name] = tonumber(id)
	end
	ids["Jewel 1"] = tonumber(text:match('<Socket nodeId="%d+" itemId="(%d+)"'))
	return ids
end

--- Loads the passive trees of the base builds, so that no build has to load one.
local function load_trees(bases)
	local main = launch.main
	for _, name in ipairs(bases.names) do
		for version in bases[name].text:gmatch('treeVersion="([^"]+)"') do
			main:LoadTree(version)
		end
	end
	-- This call also sets the jewel radii, and a new process starts with those of the latest tree.
	main:LoadTree(latestTreeVersion)
end

local bases = base_build.load_all(dir .. "/builds")
load_trees(bases)
local finder = search.new(bases, jobs)
local replayer = replay.new(bases, jobs, finder)
finder.load_bases()
for _, name in ipairs(bases.names) do
	output.write_base(dir .. "/base-golden/" .. name .. ".json", upstream_commit, bases[name].flat)
end

local excluded = {}
for _, id in ipairs(require("matrix.excluded")[game]) do
	excluded[id] = true
end
local seen_excluded = {}

local expected_errors = require("matrix.upstream_errors")[game]

local builder = case_builder.new(game, bases, catalog.load(bases), slot_ids(bases[bases.names[1]].text))
for _, kind in ipairs(KINDS) do
	local candidates = {}
	for _, case in ipairs(builder[kind]()) do
		if excluded[case.id] then
			seen_excluded[case.id] = true
		else
			candidates[#candidates + 1] = case
		end
	end
	local saved, earlier_no_effect = {}, {}
	if mode == "replay" then
		saved, earlier_no_effect = replay.load(dir, kind)
		-- Only a search tries the placement that stops upstream.
		for _, id in ipairs(expected_errors) do
			saved[id] = nil
		end
	end
	local found, no_effect = replayer.run(candidates, saved, earlier_no_effect)
	output.write_cases(dir .. "/cases/" .. kind .. ".jsonl", dir .. "/golden/" .. kind .. ".jsonl", found)
	output.write_ids(dir .. "/no-effect/" .. kind .. ".txt", no_effect)
	io.stderr:write(string.format("[matrix:%s] %s: %d cases, %d without effect\n", game, kind, #found, #no_effect))
end

-- Only the known cases of the captured kinds may be excluded or stop upstream.
local captured = {}
for _, kind in ipairs(KINDS) do
	captured[kind] = true
end
local missing_excluded = 0
for id in pairs(excluded) do
	if captured[id:match("^[^/]+/([^/]+)/")] and not seen_excluded[id] then
		missing_excluded = missing_excluded + 1
		io.stderr:write(id, " in excluded.lua was not generated\n")
	end
end
assert(missing_excluded == 0, missing_excluded .. " stale entries in excluded.lua")

local expected, unexpected = {}, 0
for _, id in ipairs(expected_errors) do
	if captured[id:match("^[^/]+/([^/]+)/")] then
		expected[id] = true
	end
end
for id, message in pairs(finder.failures) do
	if not expected[id] then
		unexpected = unexpected + 1
		io.stderr:write(id, " on ", message, "\n")
	end
	expected[id] = nil
end
for id in pairs(expected) do
	unexpected = unexpected + 1
	io.stderr:write(id, " does not stop upstream\n")
end
assert(unexpected == 0, unexpected .. " differences to upstream_errors.lua")
