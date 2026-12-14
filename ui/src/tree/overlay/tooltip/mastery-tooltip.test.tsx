// Node IDs, effect IDs, and geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The compared masteries are a read-only map, but the rule does not accept `ReadonlyMap`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { NODE, POINT, noop } from "./tooltip-fixtures";
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { TreeOverlay } from "../TreeOverlay";
import { createElement } from "react";

const MASTERY_HOVER = {
  node: {
    ...NODE,
    id: 50,
    kind: "mastery" as const,
    mastery_effects: [
      { id: 101, stats: ["+50 to maximum Life"], unsupported_lines: [] },
      {
        id: 102,
        stats: ["10% increased maximum Life", "10% reduced Life Recovery rate"],
        unsupported_lines: [],
      },
    ],
    name: "Life Mastery",
    stats: [],
  },
  point: POINT,
};

function renderMasteryOverlay(
  masteryEffects: Readonly<Record<string, number>>,
  comparedMasteries?: ReadonlyMap<number, number>,
): string {
  const { unmount } = render(
    createElement(TreeOverlay, {
      comparedMasteries,
      containerSize: { height: 600, width: 800 },
      hover: MASTERY_HOVER,
      masteryEffects,
      onCloseMastery: noop,
      onSetMasteryEffect: undefined,
      onUnallocateMastery: noop,
      pathLength: 0,
      preview: undefined,
      selectedMastery: undefined,
    }),
  );
  const text = screen.getByRole("tooltip").textContent;
  unmount();
  return text;
}

describe("mastery hover tooltip", () => {
  it("lists available mastery options and hides effects taken elsewhere", () => {
    const text = renderMasteryOverlay({ "99": 101 });
    expect(text).toContain("Available Mastery node options are:");
    expect(text).toContain("10% increased maximum Life");
    expect(text).not.toContain("+50 to maximum Life");
  });

  it("shows the allocated effect as stat lines", () => {
    const text = renderMasteryOverlay({ "50": 101 });
    expect(text).toContain("Life Mastery mastery+50 to maximum Life");
    expect(text).not.toContain("Available Mastery node options are:");
  });

  it("shows the effect of the compared spec, and both effects when they differ", () => {
    const comparedOnly = renderMasteryOverlay({}, new Map([[50, 101]]));
    const both = renderMasteryOverlay({ "50": 102 }, new Map([[50, 101]]));

    expect(comparedOnly).toContain("Life Mastery mastery+50 to maximum Life");
    expect(comparedOnly).not.toContain("Available Mastery");
    expect(both).toContain(
      "<- 10% increased maximum Life<- 10% reduced Life Recovery rate-> +50 to maximum Life",
    );
  });
});
