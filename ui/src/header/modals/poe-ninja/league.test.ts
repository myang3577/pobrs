import { describe, expect, it } from "vitest";
import { leagueSlug } from "./league";

describe(leagueSlug, () => {
  it("takes the league of a PoE 1 or PoE 2 builds URL", () => {
    expect(leagueSlug("https://poe.ninja/builds/settlers?class=Juggernaut")).toBe("settlers");
    expect(leagueSlug(" https://poe.ninja/poe2/builds/vaal/character/a/b")).toBe("vaal");
  });

  it("keeps other text as typed", () => {
    expect(leagueSlug("standard")).toBe("standard");
    expect(leagueSlug("https://poe.ninja/builds")).toBe("https://poe.ninja/builds");
    expect(leagueSlug("")).toBe("");
  });
});
