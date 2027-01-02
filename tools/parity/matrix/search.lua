-- Finds a placement for each case: a base build and the regions that the case replaces.
--
-- A case is `{ id, stages }`. Each stage is a list of placements `{ base, set, control, line }`:
--   control  the regions of the same build without the tested change
--   line     the tested modifier line, when the change is only a custom modifier
-- A case takes a placement of the first stage in which the change has an effect upstream.
local base_build = require("matrix.base_build")
local evaluate = require("matrix.evaluate")
local process = require("matrix.process")

local search = {}

--- Cases that the search holds in memory, and lines that one process screens.
local CHUNK, SCREEN_LINES = 1000, 60

--- Placements of a case that the search confirms after the screening of its lines.
local MAX_CONFIRMED = 3

--- Returns a text that is equal for equal builds.
function search.placement_key(base, set)
	local parts = { base }
	local regions = {}
	for region in pairs(set or {}) do
		regions[#regions + 1] = region
	end
	table.sort(regions)
	for _, region in ipairs(regions) do
		parts[#parts + 1] = region .. "\1" .. set[region]
	end
	return table.concat(parts, "\2")
end

--- Counts the values that differ between two flat outputs or deltas: all, and those that are not in
--- a nested table.
function search.count_effect(values, control)
	local all, top = 0, 0
	local function add(key)
		all = all + 1
		top = top + (key:find(".", 1, true) and 0 or 1)
	end
	for key, value in pairs(values) do
		if control[key] ~= value then
			add(key)
		end
	end
	for key in pairs(control) do
		if values[key] == nil then
			add(key)
		end
	end
	return all, top
end

local function parse_result(text)
	local disabled, body = text:match("^(%d)\n(.*)$")
	local result = { disabled = disabled == "1", delta = {} }
	for key, value in body:gmatch("([^\t\n]+)\t([^\n]+)") do
		result.delta[key] = value
	end
	return result
end

--- Orders candidates: a usable main skill, then compared values, then the number of changed values.
--- Candidates are in placement order, and the first one wins a tie. `first` ignores the counts.
local function better(a, b, first)
	if not a or a.usable ~= b.usable then
		return not a or b.usable
	end
	if first then
		return false
	elseif a.top ~= b.top then
		return b.top > a.top
	end
	return b.all > a.all
end

--- Returns the matrix entry of a case at a measured placement.
function search.entry(case, placement)
	return { id = case.id, line = case.line, base = placement.base, set = placement.set, delta = placement.delta }
end

--- Creates a search over loaded bases.
function search.new(bases, jobs)
	-- `failures` has the last message of each case that stops upstream.
	local self = { failures = {} }
	local controls = {}

	local function map(requests, work)
		local results, failures = process.map(requests, jobs, work)
		for index, request in ipairs(requests) do
			if not results[index] then
				self.failures[request.id] = request.base .. ": " .. failures[index]
			end
		end
		return results
	end

	--- Evaluates builds. Returns the delta of each one from its base.
	local function run(requests)
		local results = map(requests, function(request)
			local base = bases[request.base]
			local flat, disabled = evaluate.run(base_build.render(base, request.set))
			return (disabled and "1\n" or "0\n") .. table.concat(evaluate.delta(flat, base.flat or {}), "\n")
		end)
		local parsed = {}
		for index in ipairs(requests) do
			parsed[index] = results[index] and parse_result(results[index])
		end
		return parsed
	end

	--- Evaluates the bases. Sets their flat output.
	function self.load_bases()
		local requests = {}
		for _, name in ipairs(bases.names) do
			requests[#requests + 1] = { id = "base", base = name, set = {} }
		end
		local results = run(requests)
		for index, name in ipairs(bases.names) do
			assert(results[index], self.failures.base)
			assert(not results[index].disabled, "the main skill of base " .. name .. " is disabled")
			bases[name].flat = results[index].delta
		end
	end

	local function run_controls(placements)
		local requests, keys = {}, {}
		for _, placement in ipairs(placements) do
			local key = search.placement_key(placement.base, placement.control)
			if next(placement.control or {}) and not controls[key] then
				controls[key] = { delta = {} }
				requests[#requests + 1] = { id = placement.id, base = placement.base, set = placement.control }
				keys[#keys + 1] = key
			end
		end
		for index, result in pairs(run(requests)) do
			controls[keys[index]] = result
		end
	end

	--- Counts the effect of each placement. Sets `all`, `top`, `usable`, and `delta`.
	function self.measure(placements)
		run_controls(placements)
		local results = run(placements)
		for index, placement in ipairs(placements) do
			local result = results[index]
			placement.all = 0
			if result then
				local control = next(placement.control or {}) and controls[search.placement_key(placement.base, placement.control)]
				placement.delta = result.delta
				placement.all, placement.top = search.count_effect(result.delta, control and control.delta or {})
				placement.usable = placement.top > 0 and not result.disabled
			end
		end
	end

	--- Calculates the modifier lines of a group in one process.
	local function screen_group(group)
		local lines, counts = { "" }, {}
		for _, placement in ipairs(group.placements) do
			lines[#lines + 1] = placement.line
		end
		local control
		evaluate.screen(base_build.render(bases[group.base], group.set), lines, function(index, flat, disabled)
			if index == 1 then
				control = flat
				return
			end
			local all, top = search.count_effect(flat, control)
			counts[#counts + 1] = string.format("%d %d %d", all, top, (top > 0 and not disabled) and 1 or 0)
		end)
		return table.concat(counts, "\n")
	end

	local function new_group(placement)
		return { id = placement.id, base = placement.base, set = placement.control or {}, placements = {} }
	end

	--- Estimates the effect of placements that only add a modifier line. Sets `all`, `top`, and
	--- `usable`.
	function self.screen(placements)
		local open, groups = {}, {}
		for _, placement in ipairs(placements) do
			local key = search.placement_key(placement.base, placement.control)
			local group = open[key]
			if not group or #group.placements == SCREEN_LINES then
				group = new_group(placement)
				open[key] = group
				groups[#groups + 1] = group
			end
			table.insert(group.placements, placement)
		end
		local results = process.map(groups, jobs, screen_group)
		-- One line that fails stops the group, so each line of the group gets its own process.
		local failed = {}
		for index, group in ipairs(groups) do
			for _, placement in ipairs(results[index] and {} or group.placements) do
				local single = new_group(placement)
				single.placements[1] = placement
				failed[#failed + 1] = single
			end
		end
		local retried = map(failed, screen_group)
		for _, pair in ipairs({ { groups, results }, { failed, retried } }) do
			for index, group in ipairs(pair[1]) do
				local order = 0
				for all, top, usable in (pair[2][index] or ""):gmatch("(%d+) (%d+) (%d)") do
					order = order + 1
					local placement = group.placements[order]
					placement.all, placement.top, placement.usable = tonumber(all), tonumber(top), usable == "1"
				end
			end
		end
	end

	--- Returns the best placement of a case that is not in `rejected`.
	local function select_best(case, placements, rejected)
		local best
		for _, placement in ipairs(placements) do
			if (placement.all or 0) > 0 and not rejected[placement] and better(best, placement, case.first) then
				best = placement
			end
		end
		return best
	end

	--- Screens the modifier lines of the cases and confirms the best placement of each one.
	local function run_lines(cases, stage, found)
		local all = {}
		for _, case in ipairs(cases) do
			for _, placement in ipairs(case.stages[stage]) do
				placement.id = case.id
				all[#all + 1] = placement
			end
		end
		self.screen(all)
		local rejected, open = {}, cases
		for _ = 1, MAX_CONFIRMED do
			local chosen, owners = {}, {}
			for _, case in ipairs(open) do
				local best = select_best(case, case.stages[stage], rejected)
				if best and not (found[case.id] and not best.usable) then
					chosen[#chosen + 1] = best
					owners[#owners + 1] = case
				end
			end
			self.measure(chosen)
			open = {}
			for index, placement in ipairs(chosen) do
				if placement.all > 0 then
					found[owners[index].id] = placement
				else
					rejected[placement] = true
					open[#open + 1] = owners[index]
				end
			end
		end
	end

	--- Evaluates every placement of the cases and takes the best one of each.
	local function run_builds(cases, stage, found)
		local all = {}
		for _, case in ipairs(cases) do
			for _, placement in ipairs(case.stages[stage]) do
				placement.id = case.id
				all[#all + 1] = placement
			end
		end
		self.measure(all)
		for _, case in ipairs(cases) do
			local best = select_best(case, case.stages[stage], {})
			if best and (best.usable or not found[case.id]) then
				found[case.id] = best
			end
		end
	end

	local function run_stage(cases, stage, found)
		local lines, builds = {}, {}
		for _, case in ipairs(cases) do
			local first = case.stages[stage][1]
			if first then
				table.insert(first.line and lines or builds, case)
			end
		end
		run_lines(lines, stage, found)
		run_builds(builds, stage, found)
	end

	local function run_chunk(cases, found)
		local open, stage = cases, 1
		while #open > 0 do
			run_stage(open, stage, found)
			stage = stage + 1
			local rest = {}
			for _, case in ipairs(open) do
				case.stages[stage - 1] = {}
				if case.stages[stage] and not (found[case.id] and found[case.id].usable) then
					rest[#rest + 1] = case
				end
			end
			open = rest
		end
	end

	--- Searches a placement for each case. Returns the entries of the found cases in input order, and
	--- the IDs of the cases without an effect.
	function self.run(cases)
		local result, no_effect = {}, {}
		for start = 1, #cases, CHUNK do
			local chunk, found = {}, {}
			for index = start, math.min(start + CHUNK - 1, #cases) do
				chunk[#chunk + 1] = cases[index]
			end
			run_chunk(chunk, found)
			for _, case in ipairs(chunk) do
				local placement = found[case.id]
				if placement then
					result[#result + 1] = search.entry(case, placement)
				elseif not self.failures[case.id] then
					no_effect[#no_effect + 1] = case.id
				end
			end
			io.stderr:write(string.format("[matrix] %d of %d cases\n", math.min(start + CHUNK - 1, #cases), #cases))
		end
		return result, no_effect
	end

	return self
end

return search
