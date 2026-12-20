-- Encodes upstream's global skill stat map for comparison with data-src.
local src = assert(os.getenv("POB_SRC"), "set POB_SRC")
local out_path = assert(os.getenv("SKILL_STAT_MAP_OUT"), "set SKILL_STAT_MAP_OUT")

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
local source = dofile(src .. "/Data/SkillStatMap.lua")
local json = codec.encode_stat_map(source(codec.make_mod, codec.make_flag, codec.make_skill_data))

local file = assert(io.open(out_path, "w"))
file:write(json, "\n")
file:close()
