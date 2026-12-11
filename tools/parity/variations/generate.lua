-- Generated cases:
--   granted   a granted or triggered skill as the main skill
--   disabled  a weapon change that disables the main skill
local dkjson = require("dkjson")
local edits = require("variations.edits")
local evaluate = require("matrix.evaluate")
local xml = require("xml")

local generate = {}

--- Weapons that a weapon change tries, in order. A base gets the first one that disables its main
--- skill.
local WEAPONS = {
	poe1 = {
		"Crude Bow",
		"Driftwood Wand",
		"Driftwood Sceptre",
		"Driftwood Club",
		"Driftwood Maul",
		"Glass Shank",
		"Nailed Fist",
		"Rusted Sword",
		"Gnarled Branch",
	},
	poe2 = {
		"Gemini Bow",
		"Withered Wand",
		"Rattling Sceptre",
		"Wooden Club",
		"Felled Greatclub",
		"Chiming Staff",
		"Hardwood Spear",
		"Makeshift Crossbow",
		"Glass Shank",
	},
}

--- Text of a matrix case that can grant a skill.
local GRANTS = {
	poe1 = { "Grants", "Trigger", "Curse Enemies", "Cast", "Summon", "Manifest", "xplode", "Snipe" },
	poe2 = { "Grants Skill", "Trigger", "Curse", "xplode" },
}

local function is_triggered(skill)
	local data, types, effect = skill.skillData or {}, skill.skillTypes or {}, skill.activeEffect or {}
	return data.triggered
		or data.triggeredByUnique
		or types[SkillType.Triggered]
		or types[SkillType.InbuiltTrigger]
		or (effect.grantedEffect and effect.grantedEffect.triggered)
		or (effect.srcInstance and effect.srcInstance.triggered)
end

--- Returns the XML text of each group of the active skill set, as upstream saves it.
local function group_texts(skills)
	local root = { elem = "Skills" }
	skills:Save(root)
	local texts = {}
	for index, id in ipairs(skills.skillSetOrderList) do
		if id == skills.activeSkillSetId then
			for i, node in ipairs(root[index]) do
				texts[i] = assert(xml.ComposeXML(node)):gsub("^<%?xml[^\n]*\n", "")
			end
		end
	end
	return texts
end

--- Returns the ID of the main skill of the loaded build.
function generate.main_skill()
	local skill = build.calcsTab.mainEnv.player.mainSkill
	return skill.activeEffect.grantedEffect.id
end

--- Loads a base build and returns its output, its skill groups, and its weapons as JSON text.
function generate.scan(text)
	local flat, disabled = evaluate.run(text)
	local skills = build.skillsTab
	local texts = group_texts(skills)
	local groups = {}
	for i, group in ipairs(skills.socketGroupList) do
		local entry = {
			source = group.source,
			enabled = group.enabled and true or false,
			main = group.mainActiveSkill or 1,
			xml = texts[i],
			skills = {},
		}
		for k, skill in ipairs(group.displaySkillList or {}) do
			local effect = skill.activeEffect.grantedEffect
			entry.skills[k] = { id = effect.id, name = effect.name, triggered = is_triggered(skill) and true or false }
		end
		groups[i] = entry
	end
	local items = build.itemsTab
	return dkjson.encode({
		flat = flat,
		disabled = disabled,
		main_group = build.mainSocketGroup,
		groups = groups,
		item_set = items.activeItemSetId,
		second_set = items.activeItemSet.useSecondWeaponSet and true or false,
		weapon = items.slots["Weapon 1"].selItemId or 0,
		swap_weapon = items.slots["Weapon 1 Swap"].selItemId or 0,
	})
end

--- Returns `true` for a matrix case whose change can grant a skill.
function generate.may_grant(game, case)
	if case.id:match("^[^/]+/tree/") then
		return true
	end
	local text = table.concat({ case.line or "" }, "\n")
	for _, value in pairs(case.set) do
		text = text .. "\n" .. value
	end
	for _, word in ipairs(GRANTS[game]) do
		if text:find(word, 1, true) then
			return true
		end
	end
	return false
end

--- Returns the edits that make group `i`, skill `k` the main skill.
local function select_edits(text, scan, i, k)
	local list = {}
	local function add(edit)
		list[#list + 1] = edit
		text = edits.apply(text, { edit })
	end
	local saved = #edits.groups(text)
	local index = i
	if i > saved then
		add(edits.add_group(text, scan.groups[i].xml))
		index = saved + 1
	end
	local group = edits.groups(text)[index]
	if k ~= tonumber(edits.attribute(text, group, "mainActiveSkill") or "1") then
		add(edits.set_attribute(text, group, "mainActiveSkill", tostring(k)))
	end
	local build_element = assert(edits.elements(text, "Build")[1], "the build has no <Build>")
	add(edits.set_attribute(text, build_element, "mainSocketGroup", tostring(index)))
	return list
end

local function short_name(base)
	return (base:gsub("^pobbin_", ""))
end

--- Returns the granted kind candidates of a base. A candidate has `expect_main`: the case is kept if
--- upstream calculates that skill as the main skill. A skill of `build` in `seen` is not a candidate
--- again: the bases of the matrix share their build.
function generate.granted(game, base, build_name, text, scan, seen)
	local candidates = {}
	local is_matrix = base:find("/", 1, true) ~= nil
	local saved = #edits.groups(text)
	for i, group in ipairs(scan.groups) do
		for k, skill in ipairs(group.skills) do
			local wanted
			if is_matrix then
				wanted = i > saved and group.source ~= nil
			else
				wanted = group.enabled
					and (group.source ~= nil or skill.triggered)
					and not (i == scan.main_group and k == group.main)
			end
			local key = build_name .. "\1" .. skill.id
			if wanted and not seen[key] then
				seen[key] = true
				local name = is_matrix and base:gsub("^[^/]+/", "") or short_name(base)
				local id = string.format("%s/variations/granted/%s/%s", game, name, skill.name)
				-- Two groups of a base can grant skills with the same name.
				local count = (seen[id] or 0) + 1
				seen[id] = count
				candidates[#candidates + 1] = {
					id = count == 1 and id or string.format("%s %d", id, count),
					base = base,
					edits = select_edits(text, scan, i, k),
					expect_main = skill.id,
				}
			end
		end
	end
	return candidates
end

--- Returns the disabled kind candidates of a base. The case is kept if upstream disables the main
--- skill. Of the weapons, the first one that does is kept.
function generate.disabled(game, base, text, scan)
	local candidates = {}
	if scan.disabled or scan.weapon == 0 then
		return candidates
	end
	for order, weapon in ipairs(WEAPONS[game]) do
		candidates[#candidates + 1] = {
			id = string.format("%s/variations/disabled/%s/%s", game, short_name(base), weapon),
			base = base,
			edits = { edits.replace_item(text, scan.weapon, "Rarity: NORMAL\n" .. weapon) },
			expect_disabled = true,
			weapon_order = order,
		}
	end
	if scan.swap_weapon ~= 0 and not scan.second_set then
		for _, set in ipairs(edits.elements(text, "ItemSet")) do
			if edits.attribute(text, set, "id") == tostring(scan.item_set) then
				candidates[#candidates + 1] = {
					id = string.format("%s/variations/disabled/%s/weapon swap", game, short_name(base)),
					base = base,
					edits = { edits.set_attribute(text, set, "useSecondWeaponSet", "true") },
					expect_disabled = true,
				}
			end
		end
	end
	return candidates
end

return generate
