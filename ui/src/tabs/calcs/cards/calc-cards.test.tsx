import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { CalcCards } from "./CalcCards";
import type { StatMap } from "../../../backend/types";
import { createElement } from "react";

function rowTexts(section: string, stats: StatMap): (string | null)[] {
  render(createElement(CalcCards, { game: "poe1", stats }));
  const rows = screen
    .getByRole("region", { name: `Skill Offence: ${section}` })
    .querySelectorAll(".stat-row");
  return [...rows].map((row) => row.textContent);
}

describe("skill offence card", () => {
  it("shows the exerts and the uptime of each warcry that exerts the attack", () => {
    expect(rowTexts("Warcries", { SeismicExertsCount: 4, SeismicUpTimeRatio: 62.5 })).toStrictEqual(
      ["Seismic Cry Uptime62.5%", "Seismic Cry Exerts4"],
    );
  });

  it("shows the trigger radius of traps and the radii of mines", () => {
    expect(
      rowTexts("Traps and mines", {
        MineAuraRadiusMetre: 3.5,
        MineDetonationRadiusMetre: 6,
        TrapTriggerRadiusMetre: 1,
      }),
    ).toStrictEqual([
      "Trap Trigger Radius (m)1.0",
      "Mine Detonation Radius (m)6.0",
      "Mine Aura Radius (m)3.5",
    ]);
  });

  it("shows the number of mirages of General's Cry", () => {
    expect(rowTexts("Skill details", { QuantityMultiplier: 5 })).toStrictEqual([
      "Quantity Multiplier5",
    ]);
  });
});
