-- Exports upstream `Data/BossSkills.lua` in the `boss_skills` bundle format for
-- `tools/data-gen/check_data_parity.sh`.

local src = assert(os.getenv("POB_SRC"), "POB_SRC must be set")
local out_path = assert(os.getenv("BOSS_SKILLS_OUT"), "BOSS_SKILLS_OUT must be set")

local script_dir = assert(arg[0]:match("^(.*)/[^/]*$"), "cannot find script directory")
local codec = dofile(script_dir .. "/stat_map_codec.lua")

local function enemy_mod(name, value)
	return codec.encode(value == "flag" and codec.make_flag(name) or codec.make_mod(name, "BASE", value, 0, 0))
end

local function variant(name, skill, uber)
	local scale = uber and skill.UberDamageMultiplier or 1
	local damage = {}
	for kind, roll in pairs(skill.DamageMultipliers) do
		damage[kind] = { lowest = roll[1] * scale, per_roll_percent = roll[2] * scale }
	end
	local penetration = {}
	for kind, value in pairs(skill.DamagePenetrations or {}) do
		local uber_value = uber and (skill.UberDamagePenetrations or {})[kind]
		penetration[kind] = tonumber(uber_value or value)
	end
	local stats = skill.additionalStats or {}
	stats = uber and stats.uber or stats.base or {}
	local mods = {}
	for _, stat in ipairs(codec.sorted_string_keys(stats)) do
		mods[#mods + 1] = enemy_mod(stat, stats[stat])
	end
	if name == "Atziri Flameblast" and uber then
		mods[#mods + 1] = codec.encode(codec.make_mod("Damage", "INC", 60, 0, 0))
	end
	local encoded = codec.encode({
		damage_type = skill.DamageType,
		speed = uber and skill.UberSpeed or skill.speed,
		crit_chance = skill.critChance,
		damage = damage,
	})
	local pen = next(penetration) and codec.encode(penetration) or "{}"
	return encoded:sub(1, -2) .. ',"penetration":' .. pen .. ',"enemy_mods":[' .. table.concat(mods, ",") .. "]}"
end

local skills = dofile(src .. "/Data/BossSkills.lua").bossSkills
local lines = {}
for _, name in ipairs(codec.sorted_string_keys(skills)) do
	local skill = skills[name]
	lines[#lines + 1] = string.format(
		'%s:{"pinnacle_is_uber":%s,"base":%s,"uber":%s}',
		codec.str(name),
		tostring(skill.earlierUber == true),
		variant(name, skill, false),
		variant(name, skill, true)
	)
end

local file = assert(io.open(out_path, "w"))
file:write("{" .. table.concat(lines, ",\n") .. "}\n")
file:close()
