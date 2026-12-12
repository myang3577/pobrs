// Node IDs, deltas, and gold prices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import type { NodeDiffPreview } from "../../../backend/types";
import { NodeDiffSections } from "./NodeDiffSections";
import { createElement } from "react";

function diff(allocated: boolean, removed: readonly number[], value: number): NodeDiffPreview {
  return {
    allocated,
    deltas: [
      {
        after: value,
        before: 0,
        delta: value,
        improved: value > 0,
        line: `${value} Life`,
        stat: "Life",
      },
    ],
    node_id: 5,
    removed_nodes: removed,
  };
}

describe(NodeDiffSections, () => {
  it("shows the node alone and its path with upstream headings", () => {
    render(
      createElement(NodeDiffSections, {
        alone: diff(true, [], 10),
        ascendancy: false,
        goldPerPoint: 100,
        pathLength: 3,
        preview: diff(true, [], 30),
      }),
    );

    expect(screen.getByText("Allocating this node will give you:")).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("Allocating this node and all nodes leading to it will give you:"),
    ).toBeInstanceOf(HTMLElement);
    expect(screen.queryByText(/Gold/u)).toBeNull();
  });

  it("shows the dependent nodes and the gold to unallocate them", () => {
    const { container } = render(
      createElement(NodeDiffSections, {
        alone: diff(false, [5], -10),
        ascendancy: false,
        goldPerPoint: 1215,
        pathLength: 0,
        preview: diff(false, [5, 6, 7], -30),
      }),
    );

    expect(screen.getByText("Unallocating this node will give you:")).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("Unallocating this node and all nodes depending on it will give you:"),
    ).toBeInstanceOf(HTMLElement);
    expect(container.querySelector(".tree-tooltip-gold")?.textContent).toBe(
      "3 points gained from unallocating these nodes3,645 Gold required to unallocate these nodes",
    );
  });

  it("charges five times the gold for an ascendancy node and says when nothing changes", () => {
    const { container } = render(
      createElement(NodeDiffSections, {
        alone: undefined,
        ascendancy: true,
        goldPerPoint: 100,
        pathLength: 0,
        preview: { ...diff(false, [9], 0), deltas: [] },
      }),
    );

    expect(container.querySelector(".tree-tooltip-gold")?.textContent).toBe(
      "500 Gold required to unallocate this node",
    );
    expect(screen.getByText("No changes from unallocating this node.")).toBeInstanceOf(HTMLElement);
  });
});
