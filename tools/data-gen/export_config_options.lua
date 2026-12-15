-- Run after the other data encoders. ConfigOptions.lua uses data initialized by PoB.
return function(codec, game, script_dir)
	dofile("HeadlessWrapper.lua")
	local effects = dofile(script_dir .. "/export_config_effects.lua")(codec, game)
	local options = require("Modules.ConfigOptions")
	local sections = {}
	local section

	local function array(items)
		return "[" .. table.concat(items, ",") .. "]"
	end

	-- Encodes `fields` and adds the fields of `encoded`, which holds JSON text.
	local function object(fields, encoded)
		local json = codec.encode(fields):sub(1, -2)
		for _, key in ipairs(codec.sorted_string_keys(encoded)) do
			json = json .. "," .. codec.str(key) .. ":" .. encoded[key]
		end
		return json .. "}"
	end

	local function plain(text)
		return text and StripEscapes(text) or nil
	end

	local function list_tooltip(option, index, choice)
		if not option.tooltipFunc then return nil end
		local lines = {}
		local tooltip = {
			Clear = function() lines = {} end,
			AddLine = function(_, _, line) lines[#lines + 1] = plain(line) end,
			AddSeparator = function() lines[#lines + 1] = "" end,
		}
		option.tooltipFunc(tooltip, "HOVER", index, choice)
		return #lines > 0 and table.concat(lines, "\n") or nil
	end

	local function visibility(option)
		local rules = {}
		for key, value in pairs(option) do
			if type(key) == "string" and key:match("^if%u") then
				local values = {}
				for i, entry in ipairs(type(value) == "table" and value or { value }) do
					values[i] = key == "ifSkillType" and assert(codec.skill_type_names[entry]) or tostring(entry)
				end
				if key == "ifSkill" and option.includeTransfigured then
					local variants = {}
					for _, name in ipairs(values) do
						for gem_name in pairs(data.gemForBaseName) do
							if calcLib.isGemIdSame(gem_name, name, true) then
								variants[gem_name] = true
							end
						end
					end
					values = codec.sorted_string_keys(variants)
				end
				rules[#rules + 1] = { kind = key, values = values }
			end
		end
		table.sort(rules, function(a, b) return a.kind < b.kind end)
		return rules
	end

	-- Labels with these keywords stay hidden with Show All (upstream `ConfigVisibility.lua`).
	local show_all_keywords = { "recently", "in the last", "in the past", "in last", "in past", "pvp" }

	-- The tabs where "Show All Configurations" exposes an ineligible row. PoE 1 and the PoE 2
	-- Compare tab use the exclusions of PoE 1 `ConfigVisibility.isShowAllExcluded`. The PoE 2
	-- Configuration tab excludes only `ifOption` and `legacy` rows.
	local function show_all(option)
		local excluded = option.ifOption or option.ifSkill or option.ifSkillData or option.ifSkillFlag
			or option.legacy
		local label = (option.label or ""):lower()
		for _, keyword in ipairs(show_all_keywords) do
			excluded = excluded or label:find(keyword, 1, true)
		end
		if not excluded then return "everywhere" end
		if game == "poe2" and not (option.ifOption or option.legacy) then return "configurationTab" end
		return "nowhere"
	end

	local function implied_conditions(option)
		local rules = {}
		for _, name in ipairs(option.implyCondList or {}) do
			rules[#rules + 1] = { kind = "ifCond", values = { name } }
		end
		for _, actor in ipairs({ "", "Minion", "Enemy" }) do
			local name = option["imply" .. actor .. "Cond"]
			if name then
				rules[#rules + 1] = { kind = "if" .. actor .. "Cond", values = { name } }
			end
		end
		return rules
	end

	for index, option in ipairs(options) do
		if option.section then
			section = { name = plain(option.section), column = option.col, headings = {}, options = {} }
			sections[#sections + 1] = section
		elseif option.var then
			local choices = {}
			for index, choice in ipairs(option.list or {}) do
				choices[index] = object({ label = plain(choice.label), value = choice.val,
					tooltip = list_tooltip(option, index, choice) },
					{ effects = effects.of_choice(option, choice.val) })
			end
			local default = option.defaultState
			if option.defaultIndex then default = assert(option.list[option.defaultIndex]).val end
			local tooltip = option.tooltip
			if type(tooltip) == "function" then
				-- Preserve the build-dependent values for the UI to substitute.
				local output = { LowLifePercentage = -998, FullLifePercentage = 999 }
				tooltip = tooltip(nil, { calcsTab = { mainOutput = output } })
					:gsub("1098%%", "{low_life_reserved}%%"):gsub("999%%", "{full_life}%%")
			end
			section.options[#section.options + 1] = object({
				id = tostring(index),
				name = option.var,
				label = plain(option.label),
				kind = option.type,
				default = default,
				placeholder = option.defaultPlaceholderState,
				tooltip = plain(tooltip),
				visibility = visibility(option),
				implies = implied_conditions(option),
				hide_if_invalid = option.hideIfInvalid == true,
				show_all = show_all(option),
				zero_applies = effects.zero_applies(option.type),
				has_apply = option.apply ~= nil,
			}, { choices = array(choices), effects = effects.of_option(option) })
		elseif option.label then
			section.headings[#section.headings + 1] = codec.encode({ id = tostring(index),
				label = plain(option.label), before = #section.options, visibility = visibility(option),
				show_all = show_all(option) })
		end
	end
	for index, entry in ipairs(sections) do
		sections[index] = object({ name = entry.name, column = entry.column },
			{ options = array(entry.options), headings = array(entry.headings) })
	end
	return array(sections)
end
