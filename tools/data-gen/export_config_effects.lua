-- Encodes the modifiers of a config option. It runs the option's `apply` function with recorders in
-- place of the modifier lists, so that the engines get the effects of upstream as data.
--
-- A numeric option runs with each number of a range. The numbers that its modifiers get must be a
-- linear function of the input with limits. The export fails for an option that is different.
return function(codec, game)
	-- The engines calculate these options, because they read the state of other options.
	local ENGINE_OPTIONS = { enemyIsBoss = true, presetBossSkills = true }

	local function inputs_from(first, last)
		local inputs = {}
		for input = first, last do
			inputs[#inputs + 1] = input
		end
		inputs[#inputs + 1] = last + 100
		inputs[#inputs + 1] = last + 10000
		return inputs
	end

	local POSITIVE = inputs_from(1, 400)
	local FROM_ZERO = inputs_from(0, 400)
	local SIGNED = inputs_from(-400, 400)
	local INPUTS = { count = POSITIVE, countAllowZero = FROM_ZERO, float = POSITIVE, integer = SIGNED }

	local function zero_applies(kind)
		return kind == "countAllowZero" or (game == "poe2" and (kind == "integer" or kind == "float"))
	end

	local function recorder(enemy, records)
		local list = {}
		function list:AddMod(mod)
			records[#records + 1] = { enemy = enemy, replaces = false, mod = mod }
		end
		function list:NewMod(...)
			self:AddMod(modLib.createMod(...))
		end
		function list:ReplaceMod(...)
			records[#records + 1] = { enemy = enemy, replaces = true, mod = modLib.createMod(...) }
		end
		return list
	end

	local function build_stub(map_tier, map_effect)
		local controls = { multiplierMapModTier = { selIndex = map_tier } }
		setmetatable(controls, { __index = function()
			return { SetPlaceholder = function() end }
		end })
		return { configTab = { varControls = controls, input = { multiplierMapModEffect = map_effect } } }
	end

	local function record(option, value, map_tier, map_effect)
		local records = {}
		option.apply(value, recorder(false, records), recorder(true, records), build_stub(map_tier, map_effect))
		return records
	end

	-- The field of a table value that holds the number of a modifier.
	local NUMBER_FIELDS = { "value", "level" }

	-- Returns the number of a modifier, and a copy of the modifier with `codec.null` in its place.
	local function split_number(mod)
		local copy = copyTable(mod, true)
		if type(mod.value) == "number" then
			copy.value = codec.null
			return mod.value, copy
		elseif type(mod.value) ~= "table" then
			return nil, copy
		end
		copy.value = copyTable(mod.value, true)
		if mod.value.mod then
			local number, inner = split_number(mod.value.mod)
			copy.value.mod = inner
			return number, copy
		end
		for _, field in ipairs(NUMBER_FIELDS) do
			if type(mod.value[field]) == "number" then
				copy.value[field] = codec.null
				return mod.value[field], copy
			end
		end
		return nil, copy
	end

	local function encode_effect(record_entry, mod, amount, requires)
		return "{" .. table.concat({
			'"enemy":' .. tostring(record_entry.enemy),
			'"replaces":' .. tostring(record_entry.replaces),
			'"source":' .. codec.str(record_entry.source or mod.source or "Config"),
			'"amount":' .. (amount and codec.encode(amount) or "null"),
			'"requires":' .. (requires and codec.encode(requires) or "null"),
			'"modifier":' .. codec.encode(mod),
		}, ",") .. "}"
	end

	local function encode_fixed(records)
		local effects = {}
		for _, entry in ipairs(records) do
			if entry.mod.value ~= false or entry.replaces then
				effects[#effects + 1] = encode_effect(entry, entry.mod)
			end
		end
		return effects
	end

	-- Fits `scale * input + offset`, limited to `min` and `max`.
	local function fit(name, points)
		local first, last = points[1], points[#points]
		local scale, offset = 0, first[2]
		for i = 2, #points do
			local before, after = points[i - 1], points[i]
			if after[2] ~= before[2] then
				scale = (after[2] - before[2]) / (after[1] - before[1])
				offset = before[2] - scale * before[1]
				break
			end
		end
		local function line(input)
			return scale * input + offset
		end
		-- A limit holds the number at an end of the range away from the line.
		local min, max
		for _, point in ipairs({ first, last }) do
			local difference = point[2] - line(point[1])
			if difference > 1e-9 then
				min = point[2]
			elseif difference < -1e-9 then
				max = point[2]
			end
		end
		for _, point in ipairs(points) do
			local value = line(point[1])
			value = min and math.max(value, min) or value
			value = max and math.min(value, max) or value
			assert(math.abs(value - point[2]) < 1e-9, "effect of " .. name .. " is not linear")
		end
		return { scale = scale, offset = offset, min = min, max = max }
	end

	-- Encodes the records of a run for each number in `inputs`. `input_name` is the option that
	-- gives the number.
	local function encode_series(name, input_name, inputs, run, requires)
		local order, series = {}, {}
		for _, input in ipairs(inputs) do
			local seen = {}
			for _, entry in ipairs(run(input)) do
				local number, mod = split_number(entry.mod)
				local raw_source = mod.source or "Config"
				local prefix = tostring(input) .. " "
				local source = raw_source:sub(1, #prefix) == prefix
					and ("{input} " .. raw_source:sub(#prefix + 1))
					or raw_source
				mod.source = nil
				local present = mod.value ~= false or entry.replaces
				local key = table.concat({ tostring(entry.enemy), tostring(entry.replaces), source, codec.encode(mod) }, "|")
				seen[key] = (seen[key] or 0) + 1
				key = key .. "|" .. seen[key]
				if present then
					if not series[key] then
						series[key] = { enemy = entry.enemy, replaces = entry.replaces, source = source, mod = mod,
							points = {}, inputs = {} }
						order[#order + 1] = key
					end
					table.insert(series[key].inputs, input)
					if number then
						table.insert(series[key].points, { input, number })
					end
				end
			end
		end
		local effects = {}
		for _, key in ipairs(order) do
			local entry = series[key]
			local from, to = entry.inputs[1], entry.inputs[#entry.inputs]
			local count = 0
			for _, input in ipairs(inputs) do
				count = count + ((input >= from and input <= to) and 1 or 0)
			end
			assert(count == #entry.inputs, "effect of " .. name .. " has a gap")
			local amount = { input = input_name, scale = 0, offset = 0 }
			if #entry.points > 0 then
				for field, value in pairs(fit(name, entry.points)) do
					amount[field] = value
				end
			end
			amount.from = from > inputs[1] and from or nil
			amount.to = to < inputs[#inputs] and to or nil
			effects[#effects + 1] = encode_effect(entry, entry.mod, amount, requires)
		end
		return effects
	end

	local MAP_TIERS = { "HIGH", "MED", "LOW" }

	-- The effect of a map affix depends on the tier of the map and the effect of its modifiers.
	local function encode_map_affix(option, value)
		local effects = {}
		for tier, name in ipairs(MAP_TIERS) do
			local encoded = encode_series(option.var, "multiplierMapModEffect", FROM_ZERO, function(effect)
				return record(option, value, tier, effect)
			end, { name = "multiplierMapModTier", value = name })
			for _, effect in ipairs(encoded) do
				effects[#effects + 1] = effect
			end
		end
		return effects
	end

	local effects = { zero_applies = zero_applies }

	local function array(items)
		return "[" .. table.concat(items, ",") .. "]"
	end

	local function has_effects(option)
		return option.apply and not ENGINE_OPTIONS[option.var]
	end

	-- Returns the JSON array of the effects of a checkbox or a number.
	function effects.of_option(option)
		if not has_effects(option) or option.type == "list" or option.type:match("^text") then
			return "[]"
		elseif option.type == "check" then
			return array(encode_fixed(record(option, true)))
		end
		local inputs = {}
		for _, input in ipairs(assert(INPUTS[option.type], "unknown option type " .. option.type)) do
			if input ~= 0 or zero_applies(option.type) then
				inputs[#inputs + 1] = input
			end
		end
		return array(encode_series(option.var, option.var, inputs, function(input)
			return record(option, input)
		end))
	end

	-- Returns the JSON array of the effects of a list choice.
	function effects.of_choice(option, value)
		if not has_effects(option) then
			return "[]"
		elseif option.var:match("^Map[PS]%w+fix%d$") then
			return array(encode_map_affix(option, value))
		end
		return array(encode_fixed(record(option, value)))
	end

	return effects
end
