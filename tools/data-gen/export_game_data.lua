-- Exports the gems and granted effects that the Rust skill export wrote and the Legion passives of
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

local skill_json_dir = assert(os.getenv("SKILL_JSON_DIR"), "SKILL_JSON_DIR must be set")

local function read_skill_section(name)
	local input = assert(io.open(skill_json_dir .. "/" .. name .. ".json"))
	local text = input:read("*a")
	input:close()
	return text
end

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")
local str = codec.str

local array = dofile(script_dir .. "/json_fields.lua")(codec).array

-- Output -----------------------------------------------------------------------------------

local file = assert(io.open(out_path, "w"))
file:write(string.format('{"game":%s,"upstream_commit":%s,\n', str(game), str(upstream_commit)))
file:write('"gems":', read_skill_section("gems"))
file:write(',\n"skills":', read_skill_section("skills"))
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
