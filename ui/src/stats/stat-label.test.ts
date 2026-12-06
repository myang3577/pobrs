import { describe, expect, it } from "vitest";
import { statLabel } from "./stat-label";

describe(statLabel, () => {
  it("resolves known catalog stat keys to human-readable labels", () => {
    expect(statLabel("TotalDPS")).toBe("Total DPS");
    expect(statLabel("MovementSpeedMod")).toBe("Movement Speed");
    expect(statLabel("FireResist")).toBe("Fire Resistance");
    expect(statLabel("Str")).toBe("Strength");
    expect(statLabel("TotalEHP")).toBe("Total EHP");
  });

  it("falls back to splitting camelCase keys and preserves acronyms", () => {
    expect(statLabel("Ward")).toBe("Ward");
    expect(statLabel("SpellCritChance")).toBe("Spell Crit Chance");
    expect(statLabel("ChaosDotEHP")).toBe("Chaos Dot EHP");
  });
});
