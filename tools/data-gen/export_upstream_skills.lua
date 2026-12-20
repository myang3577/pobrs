-- Exports the gems, granted effects, and PoE 2 skill icons of a data folder: upstream's `Data`
-- folder, or the folder that `pob-data-gen export-skills` wrote from the game files. Used by
-- `tools/data-gen/check_data_parity.sh` to compare the two at the same game patch.

local game = assert(os.getenv("POB_GAME"), "set POB_GAME")
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local data_dir = assert(os.getenv("SKILL_DATA_DIR"), "set SKILL_DATA_DIR")
local out_path = assert(os.getenv("SKILLS_OUT"), "set SKILLS_OUT")

-- Global.lua defines the numeric `SkillType`, `ModFlag`, and `KeywordFlag` tables that skill data
-- needs. It only calls `copyTable` at load time.
function copyTable(tbl)
	local copy = {}
	for key, value in pairs(tbl) do
		copy[key] = value
	end
	return copy
end
dofile(src .. "/Data/Global.lua")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
codec.skill_type_names = codec.build_skill_type_names(SkillType)
local json = dofile(script_dir .. "/json_fields.lua")(codec)
local exported = dofile(script_dir .. "/export_skills.lua")(game, data_dir, codec, json)

local function encode_all(tbl, encode)
	local parts = {}
	for i, key in ipairs(json.sorted_keys(tbl, json.is_string_key)) do
		parts[i] = encode(key, tbl[key])
	end
	return "[" .. table.concat(parts, ",\n") .. "]"
end

-- Matches `export_assets.lua`: only non-empty PoE 2 `skills[id].icon` strings become skill icons.
local function encode_skill_icons()
	if game ~= "poe2" then
		return "{}"
	end
	local fields = {}
	for _, id in ipairs(json.sorted_keys(exported.skills, json.is_string_key)) do
		local icon = exported.skills[id].icon
		if type(icon) == "string" and icon ~= "" then
			fields[#fields + 1] = { id, codec.str(icon) }
		end
	end
	return json.obj(fields)
end

local file = assert(io.open(out_path, "w"))
file:write('{"gems":', encode_all(exported.gems, exported.encode_gem))
file:write(',\n"skills":', encode_all(exported.skills, exported.encode_skill))
file:write(',\n"skill_icons":', encode_skill_icons(), "}\n")
file:close()
