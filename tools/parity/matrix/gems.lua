-- Active and support gems as groups of a build.
local base_build = require("matrix.base_build")

local gems = {}

local LEVEL, QUALITY = 20, 20

local function attribute(text)
	return (base_build.escape(text):gsub('"', "&quot;"))
end

--- Returns the XML of a gem. `part` selects a part of a PoE 1 skill. `stat_set` is the element that
--- selects a stat set of a PoE 2 skill.
local function gem_xml(gem, level, part, stat_set)
	return string.format(
		'<Gem level="%d" quality="%d" enabled="true" count="1" gemId="%s" variantId="%s" nameSpec="%s"'
			.. ' skillId="%s" enableGlobal1="true" enableGlobal2="true"%s>%s</Gem>',
		level,
		gem.naturalMaxLevel == 1 and 0 or QUALITY,
		attribute(gem.gameId),
		attribute(gem.variantId),
		attribute(gem.name),
		attribute(gem.grantedEffectId),
		part and string.format(' skillPart="%d"', part) or "",
		stat_set or ""
	)
end

local function gem_level(gem)
	return math.min(gem.naturalMaxLevel or LEVEL, LEVEL)
end

--- Highest base of each type in `types` that upstream lists. PoE 2 keys its bases by ID.
local function highest_bases(types)
	local best = {}
	local names = {}
	for name in pairs(data.itemBases) do
		names[#names + 1] = name
	end
	table.sort(names)
	for _, name in ipairs(names) do
		local base = data.itemBases[name]
		local level = base.req and base.req.level or 0
		if types[base.type] and not base.hidden and (not best[base.type] or level > best[base.type].level) then
			best[base.type] = { name = base.name or name, level = level }
		end
	end
	return best
end

--- Returns the item text of a plain weapon for every weapon type: `{ [type] = { raw, two_handed } }`.
function gems.weapons()
	local weapons = {}
	for type, base in pairs(highest_bases(data.weaponTypeInfo)) do
		local raw = table.concat({
			"Rarity: RARE",
			"Matrix Weapon",
			base.name,
			"Quality: 20",
			"Implicits: 0",
			"Adds 20 to 40 Physical Damage",
		}, "\n")
		assert(new("Item"):Item(raw).base.type == type, "the item has another type: " .. type)
		weapons[type] = { raw = raw, two_handed = not data.weaponTypeInfo[type].oneHand }
	end
	return weapons
end

--- Returns the item text of a plain shield for every type of shield that a skill can need.
function gems.shields()
	local shields = {}
	for type, base in pairs(highest_bases({ Buckler = true, Targe = true })) do
		shields[type] = table.concat({ "Rarity: RARE", "Matrix Shield", base.name, "Implicits: 0" }, "\n")
	end
	return shields
end

local function sorted_keys(set)
	local list = {}
	for key in pairs(set or {}) do
		list[#list + 1] = key
	end
	table.sort(list)
	return list
end

local function is_usable_gem(gem)
	return gem.grantedEffect and not gem.grantedEffect.hidden and gem.variantId and gem.gameId
end

--- Returns a unique name for each gem.
local function gem_names(list)
	local count = {}
	for _, gem in ipairs(list) do
		count[gem.name] = (count[gem.name] or 0) + 1
	end
	local names = {}
	for _, gem in ipairs(list) do
		names[gem] = count[gem.name] == 1 and gem.name or (gem.name .. " (" .. gem.variantId .. ")")
	end
	return names
end

local function all_gems()
	local list, seen = {}, {}
	for _, gem in pairs(data.gems) do
		local key = gem.name .. "\0" .. tostring(gem.variantId)
		if is_usable_gem(gem) and not seen[key] then
			seen[key] = true
			list[#list + 1] = gem
		end
	end
	table.sort(list, function(a, b)
		if a.name ~= b.name then
			return a.name < b.name
		end
		return a.variantId < b.variantId
	end)
	return list
end

--- Returns every way to select the gem as the main skill: `{ label, xml, index }`. `index` is the
--- active skill of the group. Only a PoE 2 gem can have more than one.
local function selections(gem)
	local level = gem_level(gem)
	local result = { { label = "", xml = gem_xml(gem, level), index = 1 } }
	for part = 2, gem.grantedEffect.parts and #gem.grantedEffect.parts or 1 do
		result[#result + 1] = { label = " part " .. part, xml = gem_xml(gem, level, part), index = 1 }
	end
	local index = 0
	for _, effect in ipairs(data.itemMods.Runes and gem.grantedEffectList or {}) do
		if not effect.support then
			index = index + 1
			if index > 1 then
				result[#result + 1] = { label = " skill " .. index, xml = gem_xml(gem, level), index = index }
			end
			for set = 2, effect.statSets and #effect.statSets or 1 do
				local stat_set =
					string.format('<StatSetIndex grantedEffect="%s" index="%d"/>', attribute(effect.id), set)
				local label = (index > 1 and " skill " .. index or "") .. " stat set " .. set
				result[#result + 1] = { label = label, xml = gem_xml(gem, level, nil, stat_set), index = index }
			end
		end
	end
	return result
end

--- Returns the active gems as `{ name, skill, weapons, selections }`, and the support gems as
--- `{ name, xml, fits }`. `fits` has the names of the active gems that the support accepts.
function gems.all()
	local list = all_gems()
	local names = gem_names(list)
	local active, support = {}, {}
	for _, gem in ipairs(list) do
		local effect = gem.grantedEffect
		if effect.support then
			local fits = {}
			for _, other in ipairs(list) do
				local types = other.grantedEffect.skillTypes
				if
					not other.grantedEffect.support
					and types
					and calcLib.doesTypeExpressionMatch(effect.requireSkillTypes, types, other.grantedEffect.minionSkillTypes)
					and not calcLib.doesTypeExpressionMatch(effect.excludeSkillTypes, types)
				then
					fits[#fits + 1] = names[other]
				end
			end
			support[#support + 1] = { name = names[gem], xml = gem_xml(gem, gem_level(gem)), fits = fits }
		else
			active[#active + 1] = {
				name = names[gem],
				skill = gem.name,
				weapons = sorted_keys(effect.weaponTypes),
				selections = selections(gem),
			}
		end
	end
	return { active = active, support = support }
end

return gems
