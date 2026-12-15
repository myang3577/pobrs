// Node IDs, gold, and geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { LIFE_CHANGE, NODE, POINT, renderTooltip } from "../tooltip-fixtures";
import { describe, expect, it } from "vitest";
import type { NodeDiffPreview } from "../../../../backend/types";
import { screen } from "@testing-library/react";

const SOCKET = { ...NODE, id: 7, kind: "socket", name: "Jewel Socket", stats: [] } as const;
const HOVER = { node: SOCKET, point: POINT };
const ALLOCATE: NodeDiffPreview = {
  allocated: true,
  deltas: [LIFE_CHANGE],
  node_id: 7,
  removed_nodes: [],
};
const REMOVE: NodeDiffPreview = { ...ALLOCATE, allocated: false, removed_nodes: [7] };
const COMPARED_JEWELS = {
  items: [
    { id: 4, raw: "Rarity: MAGIC\nRuby of Life\nCrimson Jewel\n+5 to maximum Life", title: "Ruby" },
  ],
  sockets: [{ item_id: 4, item_title: "Ruby", node_id: 7, node_name: "Jewel Socket" }],
};

describe("socket tooltip", () => {
  it("stops after the name of an allocated socket, like upstream", () => {
    const tooltip = renderTooltip({
      alone: REMOVE,
      canEditJewel: true,
      goldPerPoint: 100,
      hover: HOVER,
      isAllocatedSocket: true,
      preview: REMOVE,
      startDistance: 4,
      thresholdAttributes: ["strength"],
    });

    expect(tooltip.textContent).toBe(
      "Jewel Socket socketCan support Strength threshold jewelsDistance to start: 4" +
        "Tip: Right click this socket to choose the jewel for this socket." +
        "Tip: Hold Shift or Ctrl to hide this tooltip.",
    );
  });

  it("shows only the jewel of the compared build in a socket that the spec lacks", () => {
    const tooltip = renderTooltip({
      comparedJewels: COMPARED_JEWELS,
      hover: HOVER,
      pathLength: 2,
      preview: ALLOCATE,
    });

    expect(screen.getByLabelText("Jewel of the compared build")).toBeInstanceOf(HTMLElement);
    expect(tooltip.textContent).toContain("Tip: Hold Shift or Ctrl to hide this tooltip.");
    expect(tooltip.textContent).not.toMatch(/Allocating|points to node/u);
  });

  it("shows the compared jewel without a label or socket name in an empty allocated socket", () => {
    const tooltip = renderTooltip({
      alone: REMOVE,
      comparedJewels: COMPARED_JEWELS,
      hover: HOVER,
      isAllocatedSocket: true,
      preview: REMOVE,
      startDistance: 4,
      thresholdAttributes: ["strength"],
    });

    expect(screen.getByLabelText("Jewel of the compared build")).toBeInstanceOf(HTMLElement);
    expect(tooltip.textContent).toContain("Distance to start: 4");
    expect(tooltip.textContent).not.toMatch(/Compared build:|Jewel Socket|threshold/u);
  });

  it("shows the hide tip of a socket on an unallocated socket", () => {
    const tooltip = renderTooltip({ hover: HOVER, pathLength: 2 });

    expect(tooltip.textContent).toContain("2 points to nodeTip:");
    expect(tooltip.textContent).toContain("Tip: Hold Shift or Ctrl to hide this tooltip.");
    expect(tooltip.textContent).not.toContain("Ctrl+C");
  });
});
