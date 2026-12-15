// Pixel coordinates and viewport dimensions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { layoutCalcCards, sectionWidthPx } from "./calc-layout";

const SAMPLE_CARDS = [
  { group: 1, height: 120, id: "SkillSelect", width: 3 },
  { group: 1, height: 100, id: "HitDamage", width: 3 },
  { group: 1, height: 80, id: "Speed", width: 1 },
  { group: 1, height: 60, id: "Crit", width: 1 },
  { group: 2, height: 90, id: "Life", width: 1 },
  { group: 3, height: 90, id: "Resist", width: 1 },
];

describe(layoutCalcCards, () => {
  it("computes upstream 230px column width with 8px gaps", () => {
    expect([sectionWidthPx(1), sectionWidthPx(3)]).toStrictEqual([230, 706]);
  });

  it("places group 2 in column 4 and group 3 in column 5 when 5 columns fit", () => {
    const layout = layoutCalcCards(SAMPLE_CARDS, 1300, 900);
    expect({
      critX: layout.positions["Crit"]?.x,
      hitDamage: layout.positions["HitDamage"],
      life: layout.positions["Life"],
      resist: layout.positions["Resist"],
      skillSelect: layout.positions["SkillSelect"],
      speedX: layout.positions["Speed"]?.x,
    }).toStrictEqual({
      critX: 242,
      hitDamage: { width: 706, x: 4, y: 158 },
      life: { width: 230, x: 718, y: 30 },
      resist: { width: 230, x: 956, y: 30 },
      skillSelect: { width: 706, x: 4, y: 30 },
      speedX: 4,
    });
  });

  it("places group 2 in column 4 and spills group 3 below group 1 in a 4-column viewport", () => {
    const layout = layoutCalcCards(SAMPLE_CARDS, 1000, 800);
    expect([
      layout.positions["Life"]?.x,
      layout.positions["Life"]?.y,
      layout.positions["Resist"]?.x,
    ]).toStrictEqual([718, 30, 480]);
    expect(layout.positions["Resist"]?.y).toBeGreaterThan(260);
  });

  it("stacks group 3 cards in column 3 in a 4-column viewport until exceeding max(viewportHeight, maxY)", () => {
    const cards = [
      { group: 1, height: 120, id: "SkillSelect", width: 3 },
      { group: 2, height: 600, id: "Life", width: 1 },
      { group: 3, height: 150, id: "Resist", width: 1 },
      { group: 3, height: 150, id: "Armour", width: 1 },
      { group: 3, height: 150, id: "Evasion", width: 1 },
      { group: 3, height: 150, id: "Block", width: 1 },
    ];
    // Four 150px cards fit under viewportHeight=800 in col 3 (x=480); the 5th overflows to col 2.
    const layout = layoutCalcCards(
      [...cards, { group: 3, height: 150, id: "Dodge", width: 1 }],
      1000,
      800,
    );
    expect([
      layout.positions["Resist"]?.x,
      layout.positions["Armour"]?.x,
      layout.positions["Evasion"]?.x,
      layout.positions["Block"]?.x,
      layout.positions["Dodge"]?.x,
    ]).toStrictEqual([480, 480, 480, 480, 242]);
  });

  it("spills groups 2 and 3 into columns 1-3 in narrow or portrait viewports", () => {
    const narrow = layoutCalcCards(SAMPLE_CARDS, 750, 700);
    const portrait = layoutCalcCards(SAMPLE_CARDS, 960, 1200);
    expect(narrow.positions["Life"]?.x).toBeLessThanOrEqual(480);
    expect(narrow.positions["Resist"]?.x).toBeLessThanOrEqual(480);
    expect(portrait.positions["Life"]?.x).toBeLessThanOrEqual(480);
    expect(portrait.positions["Resist"]?.x).toBeLessThanOrEqual(480);
  });
});
