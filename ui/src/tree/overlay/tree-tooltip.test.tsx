// Indexes, zero, one, and geometry or format values read clearer as literals.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { TreeTooltip } from "./TreeTooltip";
import { createElement } from "react";

describe(TreeTooltip, () => {
  it("formats MovementSpeedMod as a percentage", () => {
    render(
      createElement(TreeTooltip, {
        containerSize: { height: 600, width: 800 },
        hover: {
          node: {
            ascendancy: false,
            ascendancy_name: null,
            id: 1,
            kind: "normal",
            mastery_effects: [],
            name: "Fleetfoot",
            stats: [],
            x: 0,
            y: 0,
          },
          point: { x: 10, y: 10 },
        },
        pathLength: 0,
        preview: {
          allocated: true,
          deltas: [{ after: 1.04, before: 1, delta: 0.04, stat: "MovementSpeedMod" }],
          node_id: 1,
          removed_nodes: [],
        },
      }),
    );
    expect(screen.getByRole("tooltip").textContent).toContain("+4% Movement Speed");
  });
});
