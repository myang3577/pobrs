// Stat values, levels, and requirements read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Fixtures mirror the JSON that the Rust commands return, including null.
/* oxlint-disable unicorn/no-null */

import {
  MAX_STAT_LINES,
  effectLines,
  humanizeStat,
  requirementsLine,
  statLines,
  tagsLine,
} from "./gem-tooltip-format";
import { describe, expect, it } from "vitest";
import type { GemEffectTooltip } from "../../../backend/types/gems";

const EFFECT: GemEffectTooltip = {
  attack_damage_percent: null,
  attack_speed_percent: null,
  attack_time_secs: null,
  cast_time_secs: 0,
  cooldown_secs: 4,
  cost_multiplier: null,
  costs: [
    { amount: 25, resource: "Mana" },
    { amount: 1.5, resource: "ManaPerMinute" },
  ],
  crit_chance: 6,
  damage_effectiveness_percent: 240,
  is_support: false,
  name: "Fireball",
  quality_stats: [],
  reservations: [
    { amount: 30, percent: false, resource: "Spirit" },
    { amount: 50, percent: true, resource: "Mana" },
  ],
  skill_id: "Fireball",
  stat_sets: [],
  stored_uses: 2,
};

describe("gem tooltip text", () => {
  it("humanizes raw stat keys and tags", () => {
    expect(humanizeStat("spell_minimum_base_fire_damage")).toBe("Spell Minimum Base Fire Damage");
    expect(humanizeStat("base_skill_area_of_effect_+%")).toBe("Base Skill Area Of Effect +%");
    expect(tagsLine(["spell", "projectile", "fire"])).toBe("Spell, Projectile, Fire");
  });

  it("lists the requirements that are above zero", () => {
    expect(requirementsLine({ dex: 0, int: 155, level: 70, str: 0 })).toBe(
      "Requires Level 70, 155 Int",
    );
    expect(requirementsLine({ dex: 0, int: 0, level: 0, str: 0 })).toBeUndefined();
  });

  it("formats costs, reservations, timing, and damage lines", () => {
    expect(effectLines(EFFECT)).toStrictEqual([
      "Mana Cost: 25",
      "Mana Cost: 1.5 per second",
      "Spirit Reservation: 30",
      "Mana Reservation: 50%",
      "Cast Time: Instant",
      "Cooldown Time: 4 sec",
      "Stored Uses: 2",
      "Critical Chance: 6%",
      "Effectiveness of Added Damage: 240%",
    ]);
  });

  it("formats support multipliers and attack lines", () => {
    const support = { ...EFFECT, cast_time_secs: null, cooldown_secs: null, costs: [] };
    const lines = effectLines({
      ...support,
      attack_damage_percent: 150,
      attack_speed_percent: 100,
      cost_multiplier: 130,
      crit_chance: null,
      damage_effectiveness_percent: null,
      reservations: [],
      stored_uses: null,
    });
    expect(lines).toStrictEqual([
      "Cost & Reservation Multiplier: 130%",
      "Attack Speed: 100% of base",
      "Attack Damage: 150% of base",
    ]);
  });

  it("caps the stat lines and counts the rest", () => {
    const stats = Array.from({ length: MAX_STAT_LINES + 3 }, (_unused, index) => ({
      stat: `stat_${index}`,
      value: index,
    }));
    const lines = statLines(stats);
    expect(lines).toHaveLength(MAX_STAT_LINES + 1);
    expect(lines[0]).toBe("Stat 0: 0");
    expect(lines.at(-1)).toBe("…and 3 more");
  });
});
