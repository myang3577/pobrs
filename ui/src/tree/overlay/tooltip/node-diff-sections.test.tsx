// Node IDs, deltas, and gold prices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { NodeDiffPreview } from "../../../backend/types";
import { NodeDiffSections } from "./NodeDiffSections";
import { NodeGold } from "./NodeGold";
import { TestDiffVisibility } from "../../../testing/fixtures/diff-visibility";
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
  it("shows the node alone and its path with upstream headings and the Ctrl+D tip", () => {
    render(
      createElement(NodeDiffSections, {
        alone: diff(true, [], 10),
        pathLength: 3,
        preview: diff(true, [], 30),
      }),
    );

    expect(screen.getByText("Allocating this node will give you:")).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("Allocating this node and all nodes leading to it will give you:"),
    ).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("Tip: Press Ctrl+D to disable the display of stat differences."),
    ).toBeInstanceOf(HTMLElement);
  });

  it("shows the dependent nodes", () => {
    render(
      createElement(NodeDiffSections, {
        alone: diff(false, [5], -10),
        pathLength: 0,
        preview: diff(false, [5, 6, 7], -30),
      }),
    );

    expect(screen.getByText("Unallocating this node will give you:")).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("Unallocating this node and all nodes depending on it will give you:"),
    ).toBeInstanceOf(HTMLElement);
  });

  it("says when nothing changes", () => {
    render(
      createElement(NodeDiffSections, {
        alone: undefined,
        pathLength: 0,
        preview: { ...diff(false, [9], 0), deltas: [] },
      }),
    );

    expect(screen.getByText("No changes from unallocating this node.")).toBeInstanceOf(HTMLElement);
  });

  it("tells how to show the stat changes while Ctrl+D hides them", () => {
    render(
      <TestDiffVisibility>
        <NodeDiffSections alone={undefined} pathLength={0} preview={diff(true, [], 10)} />
      </TestDiffVisibility>,
    );
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });

    expect(screen.queryByText("Allocating this node will give you:")).toBeNull();
    expect(
      screen.getByText("Tip: Press Ctrl+D to enable the display of stat differences."),
    ).toBeInstanceOf(HTMLElement);
  });
});

describe(NodeGold, () => {
  it("shows the dependent nodes and the gold to unallocate them", () => {
    const { container } = render(
      createElement(NodeGold, {
        ascendancy: false,
        goldPerPoint: 1215,
        preview: diff(false, [5, 6, 7], -30),
      }),
    );

    expect(container.textContent).toBe(
      "3 points gained from unallocating these nodes3,645 Gold required to unallocate these nodes",
    );
  });

  it("charges five times the gold for an ascendancy node and none for an allocation", () => {
    const { container, rerender } = render(
      createElement(NodeGold, {
        ascendancy: true,
        goldPerPoint: 100,
        preview: diff(false, [9], 0),
      }),
    );
    const text = container.textContent;
    rerender(
      createElement(NodeGold, { ascendancy: true, goldPerPoint: 100, preview: diff(true, [], 0) }),
    );

    expect([text, container.textContent]).toStrictEqual([
      "500 Gold required to unallocate this node",
      "",
    ]);
  });
});
