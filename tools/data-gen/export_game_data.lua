-- Exports the gems and granted effects of `export_skills.lua` and the Legion passives of
-- `export_timeless.lua` as a staged `GameDataBundle` JSON file. `pob-data-gen` merges the other
-- tables into it.
-- Run inside the pobrs-lua-parity Docker image (see export_game_data.sh):
--   POB_GAME=poe1 POB_COMMIT=<sha> POB_SRC=/pob/src GAME_DATA_OUT=/out/game-data-poe1.json \
--     luajit /tools/export_game_data.lua

local game = assert(os.getenv("POB_GAME"), "POB_GAME must be set to poe1 or poe2")
local upstream_commit = assert(os.getenv("POB_COMMIT"), "POB_COMMIT must be set")
local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("GAME_DATA_OUT"), "GAME_DATA_OUT must be set")
assert(game == "poe1" or game == "poe2", "POB_GAME must be poe1 or poe2")

-- `SKILL_DATA_DIR` has the gem and skill files that `pob-data-gen export-skills` wrote from the game
-- files and `data-src/<game>/`. Without it, the export reads upstream's.
local skill_data_dir = os.getenv("SKILL_DATA_DIR")
if skill_data_dir == nil or skill_data_dir == "" then
	skill_data_dir = src .. "/Data"
end

-- Global.lua of the skill data folder defines the numeric `SkillType`, `ModFlag`, and `KeywordFlag`
-- tables that skill and minion data needs. Upstream's only calls `copyTable` at load time.
function copyTable(tbl)
	local copy = {}
	for key, value in pairs(tbl) do
		copy[key] = value
	end
	return copy
end
dofile(skill_data_dir .. "/Global.lua")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str = codec.str
codec.skill_type_names = codec.build_skill_type_names(SkillType)

local json = dofile(script_dir .. "/json_fields.lua")(codec)
local array, sorted_keys, is_string_key = json.array, json.sorted_keys, json.is_string_key

-- Output -----------------------------------------------------------------------------------

local function write_section(file, name, tbl, encode)
	local keys = sorted_keys(tbl, is_string_key)
	file:write('"', name, '":[')
	for i, key in ipairs(keys) do
		file:write(i > 1 and ",\n" or "\n", encode(key, tbl[key]))
	end
	file:write("\n]")
	return #keys
end

local skill_data = dofile(script_dir .. "/export_skills.lua")(game, skill_data_dir, codec, json)
local gems = skill_data.gems

local file = assert(io.open(out_path, "w"))
file:write(string.format('{"game":%s,"upstream_commit":%s,\n', str(game), str(upstream_commit)))
local gem_count = write_section(file, "gems", gems, skill_data.encode_gem)
file:write(",\n")
local skill_count = write_section(file, "skills", skill_data.skills, skill_data.encode_skill)
-- Both games have Legion passives. Only PoE 1 has the lookup tables and their node index.
local legion_json, index_json = dofile(script_dir .. "/export_timeless.lua")(src, codec, array, game == "poe1")
file:write(',\n"legion":', legion_json)
if index_json then
	file:write(',\n"timeless_index":', index_json)
end
-- The staged bundle needs these keys for validation before build-uniques fills them in.
file:write(',\n"uniques":[],\n"rares":[]')
file:write("\n}\n")
file:close()

local counts = skill_data.counts()
io.stderr:write(string.format(
	"gems=%d skills=%d stat_sets_with_stat_map=%d stat_map_entries=%d "
		.. "skills_with_base_mods=%d base_mods=%d level_rows_padded=%d level_rows_truncated=%d typeless_mods_skipped=%d\n",
	gem_count,
	skill_count,
	counts.stat_map_skills,
	counts.stat_map_stats,
	counts.base_mod_skills,
	counts.base_mod_total,
	counts.padded_rows,
	counts.truncated_rows,
	codec.invalid_count
))
