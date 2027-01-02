-- Captures the variations of a game. Run it in the PoB Docker container, see capture_variations.sh.
--
-- A case is a base build with edits. A base is a real build of the corpus (`pobbin_<id>`) or a case
-- of the effect matrix (`<game>/<kind>/<name>`). The `granted` and `disabled` cases are generated
-- here; the other kinds are inputs. The output has the upstream values of each base, and of each
-- case the values that differ from its base.
local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local corpus = assert(os.getenv("CORPUS_DIR"), "CORPUS_DIR must be set")
local jobs = assert(tonumber(os.getenv("VARIATIONS_JOBS")), "VARIATIONS_JOBS must be set to a number")

dofile("HeadlessWrapper.lua")

require("inflate")()

local dkjson = require("dkjson")
local lfs = require("lfs")
local base_build = require("matrix.base_build")
local evaluate = require("matrix.evaluate")
local process = require("matrix.process")
local edits = require("variations.edits")
local generate = require("variations.generate")
local output = require("variations.output")

local dir = corpus .. "/variations/" .. game
local GENERATED = { granted = true, disabled = true }

local function read(path)
	local file = assert(io.open(path, "rb"))
	local text = file:read("*a")
	file:close()
	return text
end

local function read_lines(path)
	local list = {}
	for line in read(path):gmatch("[^\n]+") do
		list[#list + 1] = assert(dkjson.decode(line))
	end
	return list
end

local function sorted_files(path, pattern)
	local names = {}
	for entry in lfs.dir(path) do
		local name = entry:match(pattern)
		if name then
			names[#names + 1] = name
		end
	end
	table.sort(names)
	return names
end

-- Bases: the real builds and the matrix cases.
local real = {}
for _, name in ipairs(sorted_files(corpus .. "/" .. game .. "/builds", "^(.+)%.xml$")) do
	real[name] = read(corpus .. "/" .. game .. "/builds/" .. name .. ".xml")
end
local matrix_dir = corpus .. "/matrix/" .. game
local matrix_bases = base_build.load_all(matrix_dir .. "/builds")
for _, text in pairs(real) do
	evaluate.load_trees(text)
end
for _, name in ipairs(matrix_bases.names) do
	evaluate.load_trees(matrix_bases[name].text)
end
local matrix_cases, matrix_ids = {}, {}
for _, kind in ipairs(sorted_files(matrix_dir .. "/cases", "^(.+)%.jsonl$")) do
	for _, case in ipairs(read_lines(matrix_dir .. "/cases/" .. kind .. ".jsonl")) do
		matrix_cases[case.id] = case
		matrix_ids[#matrix_ids + 1] = case.id
	end
end
table.sort(matrix_ids)

local function base_text(name)
	local case = matrix_cases[name]
	if case then
		return base_build.render(matrix_bases[case.base], case.set)
	end
	return assert(real[name], "unknown base " .. name)
end

-- Cases that are inputs.
local kinds, cases = {}, {}
for _, kind in ipairs(sorted_files(dir .. "/cases", "^(.+)%.jsonl$")) do
	if not GENERATED[kind] then
		kinds[#kinds + 1] = kind
		for _, case in ipairs(read_lines(dir .. "/cases/" .. kind .. ".jsonl")) do
			case.kind = kind
			cases[#cases + 1] = case
		end
	end
end

-- Scan the bases: the real builds, the bases of the input cases, and the matrix cases that can grant
-- a skill.
local scan_names, scanned = {}, {}
local function add_scan(name)
	if not scanned[name] then
		scanned[name] = true
		scan_names[#scan_names + 1] = name
	end
end
for _, name in ipairs(sorted_files(corpus .. "/" .. game .. "/builds", "^(.+)%.xml$")) do
	add_scan(name)
end
for _, case in ipairs(cases) do
	add_scan(case.base)
end
for _, id in ipairs(matrix_ids) do
	if generate.may_grant(game, matrix_cases[id]) then
		add_scan(id)
	end
end
io.stderr:write(string.format("[variations:%s] scanning %d bases\n", game, #scan_names))
local results, failures = process.map(scan_names, jobs, function(name)
	return generate.scan(base_text(name))
end)
local scans = {}
for index, name in ipairs(scan_names) do
	if results[index] then
		scans[name] = assert(dkjson.decode(results[index]))
	elseif not matrix_cases[name] then
		error("base " .. name .. " stops upstream: " .. failures[index])
	end
end

-- Generated candidates.
local candidates, seen = {}, {}
for _, name in ipairs(scan_names) do
	local scan = scans[name]
	if scan then
		local text = base_text(name)
		local build_name = matrix_cases[name] and matrix_cases[name].base or name
		for _, candidate in ipairs(generate.granted(game, name, build_name, text, scan, seen)) do
			candidate.kind = "granted"
			candidates[#candidates + 1] = candidate
		end
		if real[name] then
			for _, candidate in ipairs(generate.disabled(game, name, text, scan)) do
				candidate.kind = "disabled"
				candidates[#candidates + 1] = candidate
			end
		end
	end
end

-- Evaluate every case.
local all = {}
for _, case in ipairs(cases) do
	all[#all + 1] = case
end
for _, case in ipairs(candidates) do
	all[#all + 1] = case
end
io.stderr:write(string.format("[variations:%s] %d cases, %d candidates\n", game, #cases, #candidates))
results, failures = process.map(all, jobs, function(case)
	local flat, disabled = evaluate.run(edits.apply(base_text(case.base), case.edits))
	return dkjson.encode({
		disabled = disabled,
		main = generate.main_skill(),
		delta = evaluate.delta(flat, scans[case.base].flat),
	})
end)

local kept = {}
local first_weapon = {}
for index, case in ipairs(all) do
	local result = results[index] and assert(dkjson.decode(results[index]))
	if not result then
		assert(GENERATED[case.kind], case.id .. " stops upstream: " .. tostring(failures[index]))
	elseif case.expect_main and (result.main ~= case.expect_main or #result.delta == 0) then
		result = nil
	elseif case.expect_disabled and not result.disabled then
		result = nil
	elseif case.weapon_order then
		if first_weapon[case.base] then
			result = nil
		else
			first_weapon[case.base] = true
		end
	end
	if result then
		case.delta = result.delta
		kept[case.kind] = kept[case.kind] or {}
		table.insert(kept[case.kind], case)
	end
end

for kind in pairs(GENERATED) do
	kinds[#kinds + 1] = kind
	output.write_cases(dir .. "/cases/" .. kind .. ".jsonl", kept[kind] or {})
end
local used = {}
for _, kind in ipairs(kinds) do
	for _, case in ipairs(kept[kind] or {}) do
		used[case.base] = true
	end
	output.write_golden(dir .. "/golden/" .. kind .. ".jsonl", kept[kind] or {})
	io.stderr:write(string.format("[variations:%s] %s: %d cases\n", game, kind, #(kept[kind] or {})))
end
output.write_bases(dir .. "/base-golden.jsonl", upstream_commit, used, scans)
