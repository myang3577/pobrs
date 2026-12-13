-- Cases whose upstream output depends on LuaJIT `pairs` iteration order of string keys (random
-- per process). They are skipped by capture so they do not enter the corpus.
return {
	poe1 = {},
	poe2 = {
		-- CalcActiveSkill.lua:87, 936 iterates pairs(stats) and writes SkillData "radius"
		-- last-write-wins: active_skill_base_secondary_area_of_effect_radius (15) races with
		-- active_skill_base_area_of_effect_radius (4).
		"poe2/skills/active/Acidic Concoction stat set 2",
		-- CalcActiveSkill.lua:87, 936: active_skill_base_tertiary_area_of_effect_radius (18)
		-- races with active_skill_base_area_of_effect_radius (31).
		"poe2/skills/active/Earthquake stat set 2",
	},
}
