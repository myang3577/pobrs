-- Exports intermediate visual asset metadata JSON from upstream PoB 1 or PoB 2 Lua tables.
-- Run inside the pobrs-lua-parity Docker image (see export_assets.sh):
--   POB_GAME=poe1 TREE_VERSIONS="3_29 3_30" TREE_ART_VERSIONS="3_30" POB_COMMIT=<sha> \
--     POB_SRC=/pob/src ASSETS_RAW_OUT=/out/raw-assets.json luajit /tools/export_assets.lua
-- `TREE_ART_VERSIONS` lists the PoE 1 tree versions with a GGG export (`tree_art`).

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local tree_versions = assert(os.getenv("TREE_VERSIONS"), "TREE_VERSIONS must be set")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local pob_src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("ASSETS_RAW_OUT"), "ASSETS_RAW_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

local ESCAPES = {
	["\\"] = "\\\\",
	['"'] = '\\"',
	["\b"] = "\\b",
	["\f"] = "\\f",
	["\n"] = "\\n",
	["\r"] = "\\r",
	["\t"] = "\\t",
}

local function str(val)
	local escaped = val:gsub('[%c\\"]', function(ch)
		return ESCAPES[ch] or string.format("\\u%04x", ch:byte())
	end)
	return '"' .. escaped .. '"'
end

local function int(val)
	return string.format("%d", math.floor(val + 0.5))
end

local function coord(val)
	return string.format("%.17g", val)
end

local function sorted_keys(tbl)
	local keys = {}
	for k in pairs(tbl or {}) do
		if type(k) == "string" then
			keys[#keys + 1] = k
		end
	end
	table.sort(keys)
	return keys
end

local function sorted_int_keys(tbl)
	local keys = {}
	for k in pairs(tbl or {}) do
		if type(k) == "number" then
			keys[#keys + 1] = k
		end
	end
	table.sort(keys)
	return keys
end

local function scalar_num(val)
	if type(val) == "table" then
		return val[#val]
	end
	return val
end

-- The sheet of the largest zoom level of a sprite category, as upstream `PassiveTree.lua` picks
-- it: the last level before 3.19, the 0.3835 level from 3.19, and the sheet itself in
-- `sprites.lua` and in the legion art.
local function encode_poe1_sheet(sheet, before_3_19)
	local resolved = sheet.filename and sheet or (before_3_19 and sheet[#sheet]) or sheet[0.3835] or sheet[1]
	assert(resolved, "sprite sheet has no known scale")
	local parts = {}
	for _, name in ipairs(sorted_keys(resolved.coords)) do
		local c = resolved.coords[name]
		parts[#parts + 1] = string.format(
			'%s:{"x":%s,"y":%s,"w":%s,"h":%s}',
			str(name),
			int(scalar_num(c.x)),
			int(scalar_num(c.y)),
			int(scalar_num(c.w)),
			int(scalar_num(c.h))
		)
	end
	return string.format(
		'{"filename":%s,"w":%s,"h":%s,"coords":{%s}}',
		str(assert(resolved.filename, "sprite sheet has no filename")),
		int(resolved.w or 0),
		int(resolved.h or 0),
		table.concat(parts, ",")
	)
end

local function encode_poe1_extra_images(extra)
	local items = {}
	for _, k in ipairs(sorted_int_keys(extra)) do
		local entry = extra[k]
		if type(entry) == "table" and type(entry.image) == "string" and entry.image ~= "" then
			items[#items + 1] = string.format(
				'{"x":%s,"y":%s,"image":%s}',
				coord(assert(entry.x, entry.image .. " has no x")),
				coord(assert(entry.y, entry.image .. " has no y")),
				str(entry.image)
			)
		end
	end
	return "[" .. table.concat(items, ",") .. "]"
end

local function encode_poe1_legion(legion)
	local categories = {}
	for _, cat in ipairs(sorted_keys(legion)) do
		local entries = legion[cat]
		local list = {}
		if cat == "treeAssets" then
			for _, sheet in ipairs(entries or {}) do
				list[#list + 1] = encode_poe1_sheet(sheet)
			end
		elseif type(entries) == "table" and #entries > 0 then
			list[#list + 1] = encode_poe1_sheet(entries[#entries])
		end
		categories[#categories + 1] = str(cat) .. ":[" .. table.concat(list, ",") .. "]"
	end
	return "{" .. table.concat(categories, ",") .. "}"
end

local function encode_dds_coords_map(dds_coords)
	local file_parts = {}
	for _, file_name in ipairs(sorted_keys(dds_coords)) do
		local entries = dds_coords[file_name]
		local entry_parts = {}
		for _, name in ipairs(sorted_keys(entries)) do
			local pos = entries[name]
			if type(pos) == "number" then
				entry_parts[#entry_parts + 1] = string.format('%s:{"slice":%s}', str(name), int(pos))
			elseif type(pos) == "table" and pos[5] ~= nil then
				entry_parts[#entry_parts + 1] = string.format(
					'%s:{"slice":%s,"rect":[%s,%s,%s,%s]}',
					str(name),
					int(pos[5]),
					int(assert(pos[1], name)),
					int(assert(pos[2], name)),
					int(assert(pos[3], name)),
					int(assert(pos[4], name))
				)
			end
		end
		file_parts[#file_parts + 1] = str(file_name) .. ":{" .. table.concat(entry_parts, ",") .. "}"
	end
	return "{" .. table.concat(file_parts, ",") .. "}"
end

local function encode_poe2_tree_assets(assets)
	local parts = {}
	for _, key in ipairs(sorted_keys(assets)) do
		local val = assets[key]
		local file_name = type(val) == "table" and val[1] or val
		if type(file_name) == "string" and file_name ~= "" then
			parts[#parts + 1] = str(key) .. ":" .. str(file_name)
		end
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- `connectionArt`: the connector art prefix of the tree, in and out of an ascendancy.
local function encode_connection_art(connection_art)
	local parts = {}
	for _, key in ipairs(sorted_keys(connection_art)) do
		parts[#parts + 1] = str(key) .. ":" .. str(connection_art[key])
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

-- PoE 2 trees before 1.0 put their art in `.dds.zst` texture arrays (`ddsCoords`). The art of 1.0
-- and later comes from GGG's `poe2-skilltree-export`, not from this file.
local function encode_poe2_tree(version)
	local tree_data = dofile(pob_src .. "/TreeData/" .. version .. "/tree.lua")
	local parts = {}
	if not tree_data.spriteCoords then
		parts[#parts + 1] = '"dds_coords":'
			.. encode_dds_coords_map(assert(tree_data.ddsCoords, version .. " has no tree art coords"))
	end
	parts[#parts + 1] = '"assets":' .. encode_poe2_tree_assets(tree_data.assets)
	parts[#parts + 1] = '"connection_art":' .. encode_connection_art(tree_data.connectionArt)
	return "{" .. table.concat(parts, ",") .. "}"
end

local function file_exists(path)
	local file = io.open(path, "rb")
	if file then
		file:close()
	end
	return file ~= nil
end

-- The art of a PoE 1 tree version. A version with a GGG export (`ggg_versions`) takes its sheets
-- and class illustrations from it, so this has only the names of its standalone images. The sprite
-- sheets are in `sprites.lua` from 3.25, in the `sprites` of `tree.lua` from 3.19, and in the
-- `skillSprites` of `tree.lua` before. The names of the standalone images in `TreeData/` that
-- upstream draws the frames and backgrounds with are in the `assets` of `tree.lua` before 3.19, and
-- in `3_19/Assets.lua` from 3.19.
local function encode_poe1_tree(version, ggg_versions)
	local dir = pob_src .. "/TreeData/" .. version
	local tree_data = dofile(dir .. "/tree.lua")
	local assets = tree_data.assets or dofile(pob_src .. "/TreeData/3_19/Assets.lua").assets
	local asset_names = {}
	for _, name in ipairs(sorted_keys(assets)) do
		asset_names[#asset_names + 1] = str(name)
	end
	local encoded_assets = '"assets":[' .. table.concat(asset_names, ",") .. "]"
	if ggg_versions[version] then
		return "{" .. encoded_assets .. "}"
	end
	local major, minor = version:match("^(%d+)_(%d+)")
	local before_3_19 = tonumber(major) * 100 + tonumber(minor) < 319
	local art = tree_data
	if file_exists(dir .. "/sprites.lua") then
		art = dofile(dir .. "/sprites.lua")
	end
	local sheets = art.sprites or art.skillSprites
	local sprite_parts = {}
	for _, cat in ipairs(sorted_keys(sheets)) do
		sprite_parts[#sprite_parts + 1] = str(cat) .. ":" .. encode_poe1_sheet(sheets[cat], before_3_19)
	end
	return '{"sprites":{'
		.. table.concat(sprite_parts, ",")
		.. '},"extra_images":'
		.. encode_poe1_extra_images(art.extraImages)
		.. ","
		.. encoded_assets
		.. "}"
end

-- Each exported tree version, keyed by version.
local function encode_trees(encode_tree)
	local parts = {}
	for version in tree_versions:gmatch("%S+") do
		parts[#parts + 1] = str(version) .. ":" .. encode_tree(version)
	end
	assert(#parts > 0, "TREE_VERSIONS has no version")
	return "{" .. table.concat(parts, ",") .. "}"
end

-- Granted effect files whose `skills[id].icon` paths key into the PoE 2 gem icon atlases.
local POE2_SKILL_FILES = { "act_dex", "act_int", "act_str", "sup_dex", "sup_int", "sup_str", "other", "minion", "spectre" }

local function encode_poe2_skill_icons()
	-- `SKILL_DATA_DIR` has the skill files that `pob-data-gen export-skills` wrote from the game
	-- files and `data-src/<game>/`. Without it, the export reads upstream's.
	local data_dir = os.getenv("SKILL_DATA_DIR")
	if data_dir == nil or data_dir == "" then
		data_dir = pob_src .. "/Data"
	end
	-- Global.lua of the data folder defines the numeric `SkillType` table that skill files read at
	-- load time. Upstream's only calls `copyTable` while loading.
	function copyTable(tbl)
		local copy = {}
		for key, value in pairs(tbl) do
			copy[key] = value
		end
		return copy
	end
	dofile(data_dir .. "/Global.lua")
	-- Mod constructors are only needed for stat maps, which this export ignores.
	local function stub()
		return {}
	end
	-- `SKILL_DATA_DIR` has the skill files that `pob-data-gen export-skills` wrote from the game
	-- files. Without it, the export reads upstream's.
	local data_dir = os.getenv("SKILL_DATA_DIR")
	if data_dir == nil or data_dir == "" then
		data_dir = pob_src .. "/Data"
	end
	local skills = {}
	for _, name in ipairs(POE2_SKILL_FILES) do
		dofile(data_dir .. "/Skills/" .. name .. ".lua")(skills, stub, stub, stub)
	end
	local parts = {}
	for _, id in ipairs(sorted_keys(skills)) do
		local icon = skills[id].icon
		if type(icon) == "string" and icon ~= "" then
			parts[#parts + 1] = str(id) .. ":" .. str(icon)
		end
	end
	return "{" .. table.concat(parts, ",") .. "}"
end

local file = assert(io.open(out_path, "w"))
file:write(string.format('{"game":%s,"upstream_commit":%s', str(game), str(upstream_commit)))

if game == "poe1" then
	-- The tree versions whose sheets come from GGG's `skilltree-export`, not from this file.
	local ggg_versions = {}
	for version in assert(os.getenv("TREE_ART_VERSIONS"), "TREE_ART_VERSIONS must be set"):gmatch("%S+") do
		ggg_versions[version] = true
	end
	local legion_data = dofile(pob_src .. "/TreeData/legion/tree-legion.lua")
	file:write(
		',"trees":',
		encode_trees(function(version)
			return encode_poe1_tree(version, ggg_versions)
		end)
	)
	file:write(',"legion_sprites":', encode_poe1_legion(legion_data))
else
	-- The gem and monster category art comes from the game files, not from this file.
	file:write(',"trees":', encode_trees(encode_poe2_tree))
	file:write(',"skill_icons":', encode_poe2_skill_icons())
end

file:write("}\n")
file:close()
