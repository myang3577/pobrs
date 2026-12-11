import { describe, expect, it } from "vitest";
import { statLabel } from "./stat-label";

describe(statLabel, () => {
  it("puts spaces between the words and keeps acronyms whole", () => {
    expect(
      ["TotalDPS", "Ward", "SpellCritChance", "ChaosDotEHP"].map((key) => statLabel(key)),
    ).toStrictEqual(["Total DPS", "Ward", "Spell Crit Chance", "Chaos Dot EHP"]);
  });
});
