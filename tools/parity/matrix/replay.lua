-- Captures the cases of a kind from its earlier files.
--
-- A saved case needs only the build of its placement. The search runs for the cases that have no
-- valid placement: new cases, cases whose placement is no longer generated, and cases whose change
-- has no usable effect there any more. Cases without an effect get a screening, and the search runs
-- for those that it finds.
local base_build = require("matrix.base_build")
local dkjson = require("dkjson")
local evaluate = require("matrix.evaluate")
local process = require("matrix.process")
local search = require("matrix.search")

local replay = {}

--- Placements that one process screens. It does not collect garbage, so each one needs memory.
local SCREEN_BUILDS = 15

--- Calls `visit` for each line of a file. A kind without an earlier capture has no file.
local function each_line(path, visit)
	local file = io.open(path, "rb")
	for line in file and file:lines() or function() end do
		if line ~= "" then
			visit(line)
		end
	end
	if file then
		file:close()
	end
end

--- Returns the saved cases of a kind by ID, and the set of the IDs without an effect.
function replay.load(dir, kind)
	local cases, no_effect = {}, {}
	each_line(dir .. "/cases/" .. kind .. ".jsonl", function(line)
		local case = assert(dkjson.decode(line))
		cases[case.id] = case
	end)
	each_line(dir .. "/no-effect/" .. kind .. ".txt", function(id)
		no_effect[id] = true
	end)
	return cases, no_effect
end

--- Returns the generated placement with the same build as a saved case, or `nil`. The generated one
--- has the current control.
local function find_placement(case, saved)
	local key = search.placement_key(saved.base, saved.set)
	for _, stage in ipairs(case.stages) do
		for _, placement in ipairs(stage) do
			if search.placement_key(placement.base, placement.set) == key then
				return placement
			end
		end
	end
	return nil
end

local function placements_of(cases)
	local lines, builds = {}, {}
	for _, case in ipairs(cases) do
		for _, stage in ipairs(case.stages) do
			for _, placement in ipairs(stage) do
				placement.id = case.id
				table.insert(placement.line and lines or builds, placement)
			end
		end
	end
	return lines, builds
end

--- Creates a replay over loaded bases. `finder` is their search.
function replay.new(bases, jobs, finder)
	local self = {}

	--- Returns one digit for each placement of a group: 1 when its change may have an effect.
	local function screen_group(group)
		local calculate = evaluate.reloader()
		local digits, control_key, control = {}, nil, nil
		for index, placement in ipairs(group) do
			local ok, all = pcall(function()
				local base = bases[placement.base]
				if placement.control_key ~= control_key then
					control_key = nil
					control = calculate(base_build.render(base, placement.control or {}))
					control_key = placement.control_key
				end
				return (search.count_effect(calculate(base_build.render(base, placement.set)), control))
			end)
			-- The search reports a change that stops upstream.
			digits[index] = (ok and all == 0) and "0" or "1"
		end
		return table.concat(digits)
	end

	--- Returns the set of the IDs of the cases that may have an effect.
	local function screen(cases)
		local affected = {}
		local lines, builds = placements_of(cases)
		finder.screen(lines)
		for _, placement in ipairs(lines) do
			if (placement.all or 0) > 0 then
				affected[placement.id] = true
			end
		end
		-- Placements with the same control share its calculation.
		for _, placement in ipairs(builds) do
			placement.control_key = search.placement_key(placement.base, placement.control)
		end
		table.sort(builds, function(a, b)
			return a.control_key < b.control_key
		end)
		local groups = {}
		for index, placement in ipairs(builds) do
			if index % SCREEN_BUILDS == 1 then
				groups[#groups + 1] = {}
			end
			table.insert(groups[#groups], placement)
		end
		local results, failures = process.map(groups, jobs, screen_group)
		for index, group in ipairs(groups) do
			local digits = assert(results[index], failures[index])
			for order, placement in ipairs(group) do
				if digits:sub(order, order) == "1" then
					affected[placement.id] = true
				end
			end
		end
		return affected
	end

	--- Calculates the cases. `saved` and `no_effect` are the results of `replay.load`. Returns the
	--- entries of the found cases, and the IDs of the cases without an effect.
	function self.run(cases, saved, no_effect)
		local placed, placements, idle, open = {}, {}, {}, {}
		for _, case in ipairs(cases) do
			local placement = saved[case.id] and find_placement(case, saved[case.id])
			if placement then
				placement.id = case.id
				placed[#placed + 1] = case
				placements[#placements + 1] = placement
			else
				table.insert(no_effect[case.id] and idle or open, case)
			end
		end
		local found, without = {}, {}
		finder.measure(placements)
		for index, placement in ipairs(placements) do
			local case = placed[index]
			if placement.usable then
				found[#found + 1] = search.entry(case, placement)
			else
				finder.failures[case.id] = nil
				open[#open + 1] = case
			end
		end
		local affected = screen(idle)
		for _, case in ipairs(idle) do
			if affected[case.id] then
				open[#open + 1] = case
			elseif not finder.failures[case.id] then
				without[#without + 1] = case.id
			end
		end
		io.stderr:write(
			string.format("[matrix] %d saved, %d screened, %d to search\n", #placements, #idle, #open)
		)
		local searched, rest = finder.run(open)
		for _, entry in ipairs(searched) do
			found[#found + 1] = entry
		end
		for _, id in ipairs(rest) do
			without[#without + 1] = id
		end
		return found, without
	end

	return self
end

return replay
