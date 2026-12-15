// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { LIFE_CHANGE, NODE, POINT, noop, renderTooltip } from "./tooltip-fixtures";
import type { NodeDiffPreview, TreeNodeView } from "../../../backend/types";
import { act, fireEvent, render, renderHook, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { TestDiffVisibility } from "../../../testing/fixtures/diff-visibility";
import type { TimelessNodeAnnotation } from "../../../backend/tree-annotations";
import type { TooltipProps } from "./tooltip-fixtures";
import { TreeOverlay } from "../TreeOverlay";
import { createElement } from "react";
import { indexAnnotations } from "../../draw/annotations";
import { useNodeDiff } from "../use-node-diff";

afterEach(() => {
  vi.useRealTimers();
});

const HOVER = { node: NODE, point: POINT };

const TIMELESS_CHANGE: TimelessNodeAnnotation = {
  display_name: "Ritual of Might",
  jewel_name: "Lethal Pride",
  node_id: 2,
  original_name: "Heavy Buffer",
  replaced: true,
  stats: ["+20 to Strength", "4% increased Attack Damage"],
};

function nodeTooltip(node: Partial<TreeNodeView>, props: Partial<TooltipProps>): HTMLElement {
  return renderTooltip({ hover: { node: { ...NODE, ...node }, point: POINT }, ...props });
}

/** The positions of `parts` in `text`, which must all be present. */
function positions(text: string, parts: readonly string[]): readonly number[] {
  return parts.map((part) => {
    const index = text.indexOf(part);
    if (index === -1) {
      throw new Error(`missing ${part} in ${text}`);
    }
    return index;
  });
}

function isAscending(values: readonly number[]): boolean {
  return values.every((value, index) => index === 0 || (values[index - 1] ?? 0) < value);
}

const ALLOCATE: NodeDiffPreview = {
  allocated: true,
  deltas: [LIFE_CHANGE],
  node_id: 2,
  removed_nodes: [],
};

describe("tree tooltip order", () => {
  it("lists the lines in the order of upstream", () => {
    const tooltip = nodeTooltip(
      {
        choice: { group: 1, kind: "tattoo" },
        flavour_text: ["Forged in the crucible of war."],
        reminder_text: ["(Does not apply to minions)"],
      },
      {
        pathLength: 3,
        preview: ALLOCATE,
        warnings: {
          globalBlock: {
            tip: "Tip: Switch to main tree (Alt+scroll) to allocate keystones",
            warning: "Cannot allocate keystones while weapon set 1 is selected",
          },
        },
      },
    );

    expect(
      isAscending(
        positions(tooltip.textContent, [
          "Heavy Buffer",
          "+10 to Strength",
          "(Does not apply to minions)",
          "Forged in the crucible of war.",
          "Tip: Right click to edit the tattoo for this node",
          "Allocating this node and all nodes leading to it will give you:",
          "Tip: Press Ctrl+D to disable the display of stat differences.",
          "3 points to node",
          "Tip: To reach this node by a different path",
          "Cannot allocate keystones while weapon set 1 is selected",
          "Tip: Hold Ctrl to hide this tooltip.",
          "Tip: Press Ctrl+C to copy this node's text.",
        ]),
      ),
    ).toBe(true);
  });

  it("shows the recipe on the title line", () => {
    const tooltip = nodeTooltip({ recipe: ["GoldenOil", "SilverOil", "AzureOil"] }, {});

    expect(
      tooltip.querySelector(".tree-tooltip-header [aria-label='Anoint recipe']"),
    ).not.toBeNull();
  });

  it("counts the trace path in place of the points", () => {
    const tooltip = renderTooltip({ pathLength: 3, tracedNodes: 5 });

    expect(tooltip.textContent).toContain("5 nodes in trace path");
    expect(tooltip.textContent).not.toContain("points to node");
  });

  it("shows the skill that a node grants in a box next to the node tooltip", () => {
    const tooltip = nodeTooltip({ granted_skills: [{ level: 20, skill_id: "Fireball" }] }, {});

    const skills = tooltip.querySelector(".tree-tooltip-skills");
    expect([skills?.parentElement, skills?.previousElementSibling?.className]).toStrictEqual([
      tooltip,
      "tree-tooltip",
    ]);
  });

  it("shows the weapon set warning of a global node", () => {
    const tooltip = nodeTooltip(
      { kind: "keystone" },
      {
        warnings: {
          globalBlock: {
            tip: "Tip: Switch to main tree (Alt+scroll) to allocate keystones",
            warning: "Cannot allocate keystones while weapon set 1 is selected",
          },
        },
      },
    );

    expect(tooltip.textContent).toContain(
      "Cannot allocate keystones while weapon set 1 is selectedTip: Switch to main tree",
    );
  });
});

describe("timeless jewel changes in the tooltip", () => {
  it("shows the conquered name and replaced stats in place", () => {
    const tooltip = renderTooltip({ timeless: TIMELESS_CHANGE });

    expect(tooltip.querySelector(".tree-tooltip-header strong")?.textContent).toBe(
      "Ritual of Might",
    );
    expect(tooltip.textContent).toContain("+20 to Strength4% increased Attack Damage");
    expect(tooltip.textContent).not.toMatch(/\+10 to Strength|Timeless jewel|Lethal Pride/u);
  });

  it("adds the stats after the stats of the node", () => {
    const tooltip = renderTooltip({
      timeless: {
        ...TIMELESS_CHANGE,
        display_name: "Heavy Buffer",
        replaced: false,
        stats: ["+5"],
      },
    });

    expect(tooltip.textContent).toContain("Heavy Buffer");
    expect(tooltip.textContent).toContain("+10 to Strength+5");
  });

  it("shows duplicate stat lines once each", () => {
    renderTooltip({ timeless: { ...TIMELESS_CHANGE, stats: ["+5", "+5"] } });

    expect(screen.getAllByText("+5").map((row) => row.textContent)).toStrictEqual(["+5", "+5"]);
  });
});

describe(TreeOverlay, () => {
  it("passes the timeless change of the hovered node to the tooltip", () => {
    const annotations = indexAnnotations({
      anointed_nodes: [{ name: "Heavy Buffer", node_id: 2, source: "Glyph Charm" }],
      class_start_paths: [],
      jewel_radii: [],
      threshold_sockets: [],
      timeless_nodes: [TIMELESS_CHANGE],
    });
    render(
      createElement(TreeOverlay, {
        annotations,
        containerSize: { height: 600, width: 800 },
        hover: HOVER,
        masteryEffects: {},
        onCloseMastery: noop,
        onSelectMasteryEffect: undefined,
        pathLength: 0,
        preview: undefined,
        selectedMastery: undefined,
      }),
    );

    const text = screen.getByRole("tooltip").textContent;
    expect(text).toContain("Ritual of Might");
    expect(text).not.toContain("Glyph Charm");
  });
});

describe("reminder_text and flavour_text in TreeTooltip", () => {
  it("renders reminder_text and flavour_text with distinct classes", () => {
    const tooltip = nodeTooltip(
      {
        flavour_text: ["Forged in the crucible of war."],
        reminder_text: ["(Does not apply to minions)"],
      },
      {},
    );
    expect(tooltip.querySelector(".tree-tooltip-reminder")?.textContent).toBe(
      "(Does not apply to minions)",
    );
    expect(tooltip.querySelector(".tree-tooltip-flavour")?.textContent).toBe(
      "Forged in the crucible of war.",
    );
  });
});

describe(useNodeDiff, () => {
  it("skips node preview IPC requests while Ctrl+D hides diffs", async () => {
    vi.useFakeTimers();
    const load = vi.fn<() => Promise<NodeDiffPreview>>().mockResolvedValue(ALLOCATE);
    const { result } = renderHook(
      () => useNodeDiff({ canPreview: true, hoveredNodeId: 2, load, revision: 1 }),
      { wrapper: TestDiffVisibility },
    );
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(120);
    });
    expect(load).not.toHaveBeenCalled();
    expect(result.current).toBeUndefined();
  });
});
