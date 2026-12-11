-- Base builds. A base is a build file with regions that a case can replace:
--   <!--region Helmet-->default text<!--end-->
local base_build = {}

local REGION = "<!%-%-region ([^>]-)%-%->(.-)<!%-%-end%-%->"

--- Loads every base build of a directory, in name order.
function base_build.load_all(dir)
	local lfs = require("lfs")
	local names = {}
	for entry in lfs.dir(dir) do
		local name = entry:match("^(.+)%.xml$")
		if name then
			names[#names + 1] = name
		end
	end
	table.sort(names)
	local bases = { names = names }
	for _, name in ipairs(names) do
		local file = assert(io.open(dir .. "/" .. name .. ".xml", "rb"))
		local base = { name = name, text = file:read("*a"), regions = {} }
		file:close()
		for region, text in base.text:gmatch(REGION) do
			base.regions[region] = text
		end
		bases[name] = base
	end
	return bases
end

--- Returns the build XML of a base with some regions replaced.
function base_build.render(base, set)
	for region in pairs(set) do
		assert(base.regions[region], "base " .. base.name .. " has no region " .. region)
	end
	return (base.text:gsub(REGION, function(region, default)
		return set[region] or default
	end))
end

--- Escapes text for an XML element body.
function base_build.escape(text)
	return (text:gsub("&", "&amp;"):gsub("<", "&lt;"):gsub(">", "&gt;"))
end

--- Returns the text of an item region.
function base_build.item(slot_id, raw)
	return string.format('<Item id="%d">\n%s\n</Item>', slot_id, base_build.escape(raw))
end

return base_build
