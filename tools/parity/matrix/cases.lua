-- Turns the game data of a catalog into cases. It uses no upstream state.
local base_build = require("matrix.base_build")

local cases = {}

--- Items that take an extra modifier line, when the line has no effect as a custom modifier.
local LINE_ITEMS = {
	{ base = "melee", slot = "Body Armour" },
	{ base = "melee", slot = "Weapon 1" },
	{ base = "bow", slot = "Weapon 1" },
	{ base = "spell", slot = "Weapon 1" },
	{ base = "melee", slot = "Flask 1" },
	{ base = "melee", slot = "Jewel 1" },
}

--- Active skills of mechanics that no base build has as its main skill.
local MECHANIC_SKILLS = {
	poe1 = {
		"Raise Zombie",
		"Summon Skeletons",
		"Summon Stone Golem",
		"Summon Raging Spirit",
		"Raise Spectre",
		"Animate Weapon",
		"Fire Trap",
		"Icicle Mine",
		"Storm Brand",
		"Blade Vortex",
		"Enduring Cry",
		"Shield Charge",
		"Siege Ballista",
		"Flame Link",
		"Arctic Armour",
		"Grace",
		"Punishment",
		"Vaal Grace",
		"Sniper's Mark",
		"Herald of Ash",
		"Essence Drain",
		"Scorching Ray",
		"Galvanic Field",
		"War Banner",
	},
	poe2 = {
		"Skeletal Arsonist",
		"Skeletal Warrior",
		"Raise Zombie",
		"Wolf Pack",
		"Furious Slam",
		"Permafrost Bolts",
		"Explosive Grenade",
		"Infernal Cry",
		"Enfeeble",
		"Sniper's Mark",
		"Herald of Ash",
		"Shield Wall",
		"Frost Bomb",
		"Contagion",
		"Ice Strike",
		"Parry",
		"Siege Ballista",
		"Falling Thunder",
		"War Banner",
	},
}

--- Minion skills that minion options are tried on.
local MINION_SKILLS = {
	poe1 = { "Raise Zombie", "Summon Skeletons", "Summon Stone Golem" },
	poe2 = { "Skeletal Arsonist", "Skeletal Warrior" },
}

--- Attacks that together use most weapon types.
local WEAPON_SKILLS = {
	poe1 = { "Frenzy" },
	poe2 = {
		"Armour Piercing Rounds",
		"Boneshatter",
		"Falling Thunder",
		"Furious Slam",
		"Lightning Arrow",
		"Whirling Slash",
	},
}

--- Companion lines of an option, and skills that a support is tried on.
local MAX_COMPANIONS, MAX_FITS = 10, 8

local GATE_GROUPS = { "conditions", "enemy_conditions", "enemy_multipliers", "mods", "multipliers", "stats" }

local function with(set, extra)
	local result = {}
	for region, text in pairs(set) do
		result[region] = text
	end
	for region, text in pairs(extra) do
		result[region] = text
	end
	return result
end

local function append(list, items)
	for _, item in ipairs(items) do
		list[#list + 1] = item
	end
	return list
end

--- Regions that set an option. An option that the base sets has its own region.
local function option_regions(base, inputs)
	local set = {}
	for _, input in ipairs(inputs) do
		if base.regions[input.var] then
			set[input.var] = input.xml
		else
			set.Options = (set.Options or "") .. input.xml
		end
	end
	return set
end

local function group_xml(game, content, index)
	local attributes = game == "poe1" and ' slot="Body Armour"' or ' set1="true" set2="true"'
	return string.format(
		'<Skill%s enabled="true" mainActiveSkill="%d" includeInFullDPS="true">%s</Skill>',
		attributes,
		index,
		content
	)
end

--- Creates the case builder of a game. `catalog` is the result of `catalog.lua`.
function cases.new(game, bases, catalog, slot_ids)
	local self = {}

	local function each_base(make)
		local placements = {}
		for _, name in ipairs(bases.names) do
			local placement = make(bases[name])
			if placement then
				placement.base = name
				placements[#placements + 1] = placement
			end
		end
		return placements
	end

	local options_by_var, options_by_gate = {}, {}
	for _, option in ipairs(catalog.options) do
		options_by_var[option.var] = option
		for _, group in ipairs(GATE_GROUPS) do
			for _, name in ipairs(option.gates[group]) do
				local key = group .. " " .. name
				options_by_gate[key] = options_by_gate[key] or {}
				table.insert(options_by_gate[key], option)
			end
		end
	end

	--- Inputs of an option value, after the inputs of the option that it depends on.
	local function inputs_of(option, value)
		local inputs = {}
		local parent = options_by_var[option.parent]
		if parent and parent.values[1] then
			inputs[1] = { var = parent.var, xml = parent.values[1].xml }
		end
		inputs[#inputs + 1] = { var = option.var, xml = value.xml }
		return inputs
	end

	-- Placements of an active skill as the main skill, in order of preference.
	local skill_placements, skill_names = {}, {}
	local selection_placements
	do
		local spell_first = { "spell", "melee", "bow" }
		function selection_placements(gem, selection)
			local set = { ["Main Skill"] = group_xml(game, selection.xml, selection.index) }
			local placements = {}
			local allowed = {}
			for _, type in ipairs(gem.weapons) do
				allowed[type] = true
			end
			if #gem.weapons == 0 then
				for _, name in ipairs(spell_first) do
					placements[#placements + 1] = { base = name, set = set }
				end
				return placements
			end
			for _, name in ipairs(bases.names) do
				if allowed[catalog.base_weapons[name]] then
					placements[#placements + 1] = { base = name, set = set }
				end
			end
			for _, type in ipairs(gem.weapons) do
				local weapon = catalog.weapons[type]
				if type == "None" then
					placements[#placements + 1] =
						{ base = "melee", set = with(set, { ["Weapon 1"] = "", ["Weapon 2"] = "" }) }
				elseif weapon then
					local extra = { ["Weapon 1"] = base_build.item(slot_ids["Weapon 1"], weapon.raw) }
					if weapon.two_handed then
						extra["Weapon 2"] = ""
					end
					placements[#placements + 1] = { base = "melee", set = with(set, extra) }
				elseif catalog.shields[type] then
					local shield = base_build.item(slot_ids["Weapon 2"], catalog.shields[type])
					placements[#placements + 1] = { base = "melee", set = with(set, { ["Weapon 2"] = shield }) }
				end
			end
			return placements
		end
	end
	for _, gem in ipairs(catalog.gems.active) do
		skill_placements[gem.name] = selection_placements(gem, gem.selections[1])
		skill_names[gem.skill] = skill_names[gem.skill] or gem.name
	end

	local function skill_set(name)
		local placements = skill_placements[skill_names[name] or name]
		return placements and placements[1]
	end

	--- Extra group with the first selection of a skill.
	local extra_groups = {}
	for _, gem in ipairs(catalog.gems.active) do
		extra_groups[gem.name] = group_xml(game, gem.selections[1].xml, 1):gsub(' slot="Body Armour"', "")
	end

	local lines_by_gate = {}
	for _, entry in ipairs(catalog.lines) do
		local gate_count = #entry.gates.skills
		for _, group in ipairs(GATE_GROUPS) do
			gate_count = gate_count + #entry.gates[group]
		end
		for _, group in ipairs(GATE_GROUPS) do
			for _, name in ipairs(entry.gates[group]) do
				local key = group .. " " .. name
				lines_by_gate[key] = lines_by_gate[key] or {}
				table.insert(lines_by_gate[key], { line = entry.line, gate_count = gate_count })
			end
		end
	end

	local function id(kind, name)
		return game .. "/" .. kind .. "/" .. name
	end

	--- Placement that adds a modifier line to a build.
	local function line_placement(base, control, line)
		return {
			base = base,
			set = with(control, { Modifiers = base_build.escape(line) }),
			control = control,
			line = line,
		}
	end

	--- Inputs that set the options of the gates.
	local function gate_inputs(gates)
		local inputs, seen = {}, {}
		for _, group in ipairs(GATE_GROUPS) do
			for _, name in ipairs(gates[group]) do
				for _, option in ipairs(options_by_gate[group .. " " .. name] or {}) do
					if not seen[option.var] and option.values[1] then
						seen[option.var] = true
						append(inputs, inputs_of(option, option.values[#option.values]))
					end
				end
			end
		end
		return inputs
	end

	local function gated_line_placements(entry)
		local inputs = gate_inputs(entry.gates)
		return #inputs == 0 and {}
			or each_base(function(base)
				return line_placement(base.name, option_regions(base, inputs), entry.line)
			end)
	end

	--- Placements of a change with the options that its modifiers depend on.
	local function gated_placements(gates, set, control)
		local inputs = gate_inputs(gates)
		return #inputs == 0 and {}
			or each_base(function(base)
				local option_set = option_regions(base, inputs)
				return { set = with(option_set, set), control = with(option_set, control) }
			end)
	end

	local function skill_line_placements(names, line)
		local placements = {}
		for _, name in ipairs(names) do
			local skill = skill_set(name)
			if skill then
				placements[#placements + 1] = line_placement(skill.base, skill.set, line)
			end
		end
		return placements
	end

	--- Placements of a change with the skills of other mechanics.
	local function mechanic_placements(set, control)
		local placements = {}
		for _, name in ipairs(MECHANIC_SKILLS[game]) do
			local skill = assert(skill_set(name), name)
			placements[#placements + 1] =
				{ base = skill.base, set = with(skill.set, set), control = with(skill.set, control) }
		end
		return placements
	end

	local function extra_skill_placements(names, line)
		local placements = {}
		for _, name in ipairs(names) do
			local group = extra_groups[skill_names[name] or name]
			if group then
				append(placements, each_base(function(base)
					return line_placement(base.name, { ["Extra Skills"] = group }, line)
				end))
			end
		end
		return placements
	end

	local function item_line_placements(line)
		local placements = {}
		local text = "\n" .. base_build.escape(line) .. "\n</Item>"
		for _, item in ipairs(LINE_ITEMS) do
			local region = bases[item.base].regions[item.slot]
			if region and region:find("</Item>", 1, true) then
				local with_line = region:gsub("%s*</Item>", function()
					return text
				end)
				placements[#placements + 1] = { base = item.base, set = { [item.slot] = with_line } }
			end
		end
		return placements
	end

	function self.mods()
		local list = {}
		for _, entry in ipairs(catalog.lines) do
			local line, skills = entry.line, entry.gates.skills
			list[#list + 1] = {
				id = id("mods", entry.wording),
				line = line,
				stages = {
					each_base(function(base)
						return line_placement(base.name, {}, line)
					end),
					gated_line_placements(entry),
					skill_line_placements(skills, line),
					extra_skill_placements(skills, line),
					skill_line_placements(MECHANIC_SKILLS[game], line),
					item_line_placements(line),
				},
			}
		end
		return list
	end

	function self.skills()
		local list = {}
		for _, gem in ipairs(catalog.gems.active) do
			for _, selection in ipairs(gem.selections) do
				list[#list + 1] = {
					id = id("skills", "active/" .. gem.name .. selection.label),
					first = true,
					stages = { selection_placements(gem, selection) },
				}
			end
		end
		for _, gem in ipairs(catalog.gems.support) do
			local function supported(region)
				return (region:gsub("</Skill>", function()
					return gem.xml .. "</Skill>"
				end, 1))
			end
			local on_fits = {}
			for index = 1, math.min(MAX_FITS, #gem.fits) do
				-- Spread the attempts over the list.
				local name = gem.fits[1 + math.floor((index - 1) * #gem.fits / MAX_FITS)] or gem.fits[index]
				local skill = assert(skill_set(name), name)
				on_fits[#on_fits + 1] = {
					base = skill.base,
					set = with(skill.set, { ["Main Skill"] = supported(skill.set["Main Skill"]) }),
					control = skill.set,
				}
			end
			list[#list + 1] = {
				id = id("skills", "support/" .. gem.name),
				stages = {
					each_base(function(base)
						return { set = { ["Main Skill"] = supported(base.regions["Main Skill"]) } }
					end),
					on_fits,
				},
			}
		end
		return list
	end

	--- Skill that attacks with a weapon type.
	local function weapon_skill(type)
		for _, name in ipairs(WEAPON_SKILLS[game]) do
			for _, gem in ipairs(catalog.gems.active) do
				for _, weapon in ipairs(gem.name == name and gem.weapons or {}) do
					if weapon == type then
						return gem
					end
				end
			end
		end
		return nil
	end

	local function item_region(entry)
		return base_build.item(slot_ids[entry.slot], entry.raw)
	end

	local function item_placements(entry)
		-- No item takes the rune, or no slot takes the item.
		if not entry.raw or not slot_ids[entry.slot] then
			return {}
		end
		local extra = { [entry.slot] = item_region(entry) }
		local alone = with(extra, { ["Weapon 2"] = "" })
		local placements = each_base(function(base)
			local has_quiver = catalog.base_weapons[base.name] == "Bow"
			if entry.slot == "Weapon 2" and (entry.quiver ~= has_quiver or base.regions["Weapon 2"]:find("%S") == nil) then
				return nil
			end
			-- Only a bow fits with a quiver, and only a one-handed weapon fits with another item.
			local is_bow = entry.weapon == "Bow"
			local fits = not entry.weapon or has_quiver == is_bow and (is_bow or not entry.two_handed)
			return { set = fits and extra or alone }
		end)
		local gem = entry.weapon and weapon_skill(entry.weapon)
		if gem then
			placements[#placements + 1] = {
				base = "melee",
				set = with(entry.two_handed and alone or extra, { ["Main Skill"] = group_xml(game, gem.selections[1].xml, 1) }),
			}
		end
		return placements
	end

	local function item_cases(kind, entries)
		local list = {}
		for _, entry in ipairs(entries) do
			local stages = { item_placements(entry) }
			if kind == "uniques" then
				local set = { [entry.slot] = item_region(entry) }
				stages[2] = gated_placements(entry.gates, set, {})
				stages[3] = entry.weapon and {} or mechanic_placements(set, {})
			end
			list[#list + 1] = { id = id(kind, entry.id), stages = stages }
		end
		return list
	end

	function self.uniques()
		return item_cases("uniques", catalog.uniques)
	end

	function self.bases()
		return append(item_cases("bases", catalog.bases), item_cases("bases", catalog.runes))
	end

	--- `Build` element with the class of a tree case.
	local function build_element(entry)
		local element = bases[bases.names[1]].regions.Build
		local names = { className = entry.class, ascendClassName = entry.ascendancy }
		return (element:gsub('(%w+)="[^"]*"', function(name)
			return names[name] and string.format('%s="%s"', name, names[name])
		end))
	end

	function self.tree()
		local list = {}
		for _, entry in ipairs(catalog.passives) do
			local set = { Build = build_element(entry), Tree = entry.xml }
			local control = { Tree = entry.without }
			list[#list + 1] = {
				id = id("tree", entry.id),
				stages = {
					each_base(function()
						return { set = set, control = control }
					end),
					gated_placements(entry.gates, set, control),
					mechanic_placements(set, control),
				},
			}
		end
		return list
	end

	local function option_placements(option, value)
		return each_base(function(base)
			local set = option_regions(base, inputs_of(option, value))
			local control = option_regions(base, { inputs_of(option, value)[1] })
			local has_parent = options_by_var[option.parent] ~= nil
			if base.regions[option.var] and value.off then
				return { set = { [option.var] = value.off } }
			end
			return { set = set, control = has_parent and control or nil }
		end)
	end

	local function option_skill_placements(option, value)
		local placements = {}
		for _, name in ipairs(option.skills) do
			local skill = skill_set(name)
			if skill then
				local set = option_regions(bases[skill.base], inputs_of(option, value))
				placements[#placements + 1] = { base = skill.base, set = with(skill.set, set), control = skill.set }
			end
		end
		return placements
	end

	--- Regions of a base with an option on, and with it off. They are `nil` when no input turns the
	--- option of the base off.
	local function toggle_option(base, option, value)
		local set = option_regions(base, inputs_of(option, value))
		if not base.regions[option.var] then
			return set, {}
		elseif value.off then
			return { [option.var] = value.off }, {}
		end
		return nil, nil
	end

	--- Adds an option to builds with lines that depend on it.
	local function option_line_placements(option, value)
		local lines = {}
		for _, group in ipairs(GATE_GROUPS) do
			for _, name in ipairs(option.gates[group]) do
				append(lines, lines_by_gate[group .. " " .. name] or {})
			end
		end
		table.sort(lines, function(a, b)
			if a.gate_count ~= b.gate_count then
				return a.gate_count < b.gate_count
			end
			return a.line < b.line
		end)
		local placements = {}
		for index = 1, math.min(MAX_COMPANIONS, #lines) do
			local control = { Modifiers = base_build.escape(lines[index].line) }
			append(placements, each_base(function(base)
				local set = toggle_option(base, option, value)
				return set and { set = with(control, set), control = control }
			end))
		end
		return placements
	end

	--- Adds an option to builds with a skill of the option as an extra skill.
	local function option_extra_skill_placements(option, value)
		local placements = {}
		for _, name in ipairs(option.skills) do
			local group = extra_groups[skill_names[name] or name]
			if group then
				local control = { ["Extra Skills"] = group }
				append(placements, each_base(function(base)
					local set = toggle_option(base, option, value)
					return set and { set = with(control, set), control = control }
				end))
			end
		end
		return placements
	end

	--- Adds a minion option to builds with a minion skill.
	local function option_minion_placements(option, value)
		local placements = {}
		for _, name in ipairs(option.var:find("^minion") and MINION_SKILLS[game] or {}) do
			local skill = skill_set(name)
			placements[#placements + 1] = {
				base = skill.base,
				set = with(skill.set, option_regions(bases[skill.base], inputs_of(option, value))),
				control = skill.set,
			}
		end
		return placements
	end

	function self.config()
		local list = {}
		for _, option in ipairs(catalog.options) do
			for _, value in ipairs(option.values) do
				list[#list + 1] = {
					id = id("config", value.id),
					stages = {
						option_placements(option, value),
						option_skill_placements(option, value),
						option_line_placements(option, value),
						option_extra_skill_placements(option, value),
						option_minion_placements(option, value),
					},
				}
			end
		end
		return list
	end

	return self
end

return cases
