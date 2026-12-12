-- Exports the spawn tags of the `validBases` of the PoE 1 rare-like uniques (`data.rareLikeUniques`
-- of `Modules/Data.lua`), which `ItemClass:CanHaveMod` checks instead of the base of the item.
-- It runs the block of `Data.lua` that defines them, with the item data that the block reads.

local BLOCK_START = "local subsumeTheSourceMods = {}"
local BLOCK_END = "%-%- Uniques %(loaded after"

local function deep_copy(tbl)
	local copy = {}
	for key, value in pairs(tbl) do
		copy[key] = type(value) == "table" and deep_copy(value) or value
	end
	return copy
end

-- Mirrors `data.itemBaseLists` of `Data.lua`: the shown bases by `type` or `type: subType`.
local function base_lists(bases)
	local lists = {}
	for name, base in pairs(bases) do
		if not base.hidden then
			local key = base.subType and (base.type .. ": " .. base.subType) or base.type
			lists[key] = lists[key] or {}
			table.insert(lists[key], { name = name, base = base })
		end
	end
	return lists
end

local function sorted_tags(base)
	local tags = {}
	for tag, value in pairs(base.tags) do
		if value then
			tags[#tags + 1] = tag
		end
	end
	table.sort(tags)
	return tags
end

return function(src, codec, array, bases)
	local file = assert(io.open(src .. "/Modules/Data.lua"))
	local text = file:read("*a")
	file:close()
	local first = assert(text:find(BLOCK_START, 1, true), "no rare-like unique block")
	local last = assert(text:find(BLOCK_END, first), "no end of the rare-like unique block")
	local block = assert(loadstring(text:sub(first, last - 1), "rareLikeUniques"))
	local mod = function(name)
		return dofile(src .. "/Data/" .. name .. ".lua")
	end
	local data = {
		itemBases = bases,
		itemBaseLists = base_lists(bases),
		itemMods = { Explicit = mod("ModExplicit"), JewelAbyss = mod("ModJewelAbyss"), JewelCharm = mod("ModJewelCharm") },
		veiledMods = mod("ModVeiled"),
	}
	setfenv(block, { data = data, copyTable = deep_copy, pairs = pairs, ipairs = ipairs, table = table })
	block()
	local titles = {}
	for title, unique in pairs(assert(data.rareLikeUniques, "no rareLikeUniques")) do
		if unique.validBases then
			titles[#titles + 1] = title
		end
	end
	assert(#titles > 0, "no rare-like unique has validBases")
	table.sort(titles)
	local entries = {}
	for i, title in ipairs(titles) do
		local valid = {}
		for _, entry in ipairs(data.rareLikeUniques[title].validBases) do
			valid[#valid + 1] = entry
		end
		-- `data.itemBaseLists` keeps the order of `pairs`; the tags of each base do not depend on it.
		table.sort(valid, function(a, b)
			return (a.name or "") < (b.name or "")
		end)
		entries[i] = codec.str(title) .. ":" .. array(valid, function(entry)
			return array(sorted_tags(entry.base), codec.str)
		end)
	end
	return "{" .. table.concat(entries, ",") .. "}"
end
