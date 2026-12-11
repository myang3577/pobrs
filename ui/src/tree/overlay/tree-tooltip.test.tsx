// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { act, fireEvent, render, renderHook, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffVisibilityProvider } from "../../shared/DiffVisibilityContext";
import type { NodeDiffPreview } from "../../backend/types";
import type { TimelessNodeAnnotation } from "../../backend/tree-annotations";
import { TreeOverlay } from "./TreeOverlay";
import { TreeTooltip } from "./TreeTooltip";
import { createElement } from "react";
import { indexAnnotations } from "../draw/annotations";
import { useNodeDiff } from "./use-node-diff";

afterEach(() => {
  vi.useRealTimers();
});

const HOVER = {
  node: {
    ascendancy: false,
    ascendancy_name: null,
    id: 2,
    kind: "notable",
    mastery_effects: [],
    name: "Heavy Buffer",
    stats: ["+10 to Strength"],
    x: 0,
    y: 0,
  },
  point: { x: 10, y: 10 },
} as const;

const TIMELESS_CHANGE: TimelessNodeAnnotation = {
  display_name: "Ritual of Might",
  jewel_name: "Lethal Pride",
  node_id: 2,
  original_name: "Heavy Buffer",
  replaced: true,
  stats: ["+20 to Strength", "4% increased Attack Damage"],
};

function renderTimeless(timeless: TimelessNodeAnnotation): void {
  render(
    createElement(TreeTooltip, {
      containerSize: { height: 600, width: 800 },
      hover: HOVER,
      pathLength: 0,
      preview: undefined,
      timeless,
    }),
  );
}

function noop(): void {
  // The overlay test does not use the mastery handlers.
}

describe("tree tooltip annotations", () => {
  it("names the item that anoints or instills the node", () => {
    render(
      createElement(TreeTooltip, {
        anointed: { name: "Heavy Buffer", node_id: 2, source: "Glyph Charm, Onyx Amulet" },
        containerSize: { height: 600, width: 800 },
        hover: HOVER,
        pathLength: 0,
        preview: undefined,
      }),
    );
    expect(screen.getByText("Granted by: Glyph Charm, Onyx Amulet")).toBeInstanceOf(HTMLElement);
  });

  it("shows the timeless jewel, the changed name, and the replaced stats", () => {
    renderTimeless(TIMELESS_CHANGE);
    const text = screen.getByRole("tooltip").textContent;
    expect(text).toContain("Timeless jewel: Lethal Pride");
    expect(text).toContain("Becomes: Ritual of Might");
    expect(text).toContain("Replaced stats:+20 to Strength4% increased Attack Damage");
    expect(text).not.toContain("Granted by");
  });

  it("shows None for a replacement without stats", () => {
    // Elegant Hubris turns small passives into Price of Glory, which has no stats.
    renderTimeless({
      ...TIMELESS_CHANGE,
      display_name: "Price of Glory",
      jewel_name: "Elegant Hubris",
      stats: [],
    });
    expect(screen.getByRole("tooltip").textContent).toContain("Replaced stats:None");
  });

  it("shows duplicate stat lines once each", () => {
    renderTimeless({ ...TIMELESS_CHANGE, stats: ["+5", "+5"] });
    expect(screen.getAllByText("+5").map((row) => row.textContent)).toStrictEqual(["+5", "+5"]);
  });

  it("shows added stats without a new name", () => {
    renderTimeless({
      ...TIMELESS_CHANGE,
      display_name: "Heavy Buffer",
      replaced: false,
      stats: ["+5"],
    });
    const text = screen.getByRole("tooltip").textContent;
    expect(text).toContain("Added stats:+5");
    expect(text).not.toContain("Becomes");
  });
});

/** The overlay over `HOVER` with a power heatmap that has one candidate, `nodeId`. */
function powerOverlay(nodeId: number): ReturnType<typeof createElement> {
  return createElement(TreeOverlay, {
    containerSize: { height: 600, width: 800 },
    hover: HOVER,
    masteryEffects: {},
    onCloseMastery: noop,
    onSetMasteryEffect: undefined,
    onUnallocateMastery: noop,
    pathLength: 4,
    power: {
      baseline_value: 200,
      entries: [{ delta: 20, node_id: nodeId, points: 4 }],
      max_abs_delta: 20,
      stat: "full_dps",
    },
    preview: undefined,
    selectedMastery: undefined,
  });
}

describe(TreeOverlay, () => {
  it("passes the annotations of the hovered node to the tooltip", () => {
    const annotations = indexAnnotations({
      anointed_nodes: [{ name: "Heavy Buffer", node_id: 2, source: "Glyph Charm" }],
      class_start_paths: [],
      jewel_radii: [],
      timeless_nodes: [],
    });
    render(
      createElement(TreeOverlay, {
        annotations,
        containerSize: { height: 600, width: 800 },
        hover: HOVER,
        masteryEffects: {},
        onCloseMastery: noop,
        onSetMasteryEffect: undefined,
        onUnallocateMastery: noop,
        pathLength: 0,
        preview: undefined,
        selectedMastery: undefined,
      }),
    );
    expect(screen.getByRole("tooltip").textContent).toContain("Granted by: Glyph Charm");
  });

  it("shows the total, per-point, and percent power of a hovered candidate", () => {
    const { rerender } = render(powerOverlay(HOVER.node.id));
    const text = screen.getByRole("tooltip").textContent;
    rerender(powerOverlay(HOVER.node.id + 1));

    expect(text).toContain("Power (Full DPS):Total: +20Per point: +5 (4 pts)Gain: +10.0%");
    expect(screen.getByRole("tooltip").textContent).not.toContain("Power (");
  });
});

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

const MASTERY_HOVER = {
  node: {
    ascendancy: false,
    ascendancy_name: null,
    id: 50,
    kind: "mastery" as const,
    mastery_effects: [
      { id: 101, stats: ["+50 to maximum Life"] },
      { id: 102, stats: ["10% increased maximum Life", "10% reduced Life Recovery rate"] },
    ],
    name: "Life Mastery",
    stats: [],
    x: 0,
    y: 0,
  },
  point: { x: 10, y: 10 },
};

function renderMasteryOverlay(masteryEffects: Readonly<Record<string, number>>): string {
  render(
    createElement(TreeOverlay, {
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
  return screen.getByRole("tooltip").textContent;
}

describe("mastery hover tooltip", () => {
  it("lists available mastery options and hides effects taken elsewhere", () => {
    const text = renderMasteryOverlay({ "99": 101 });
    expect(text).toContain("Available Mastery options:");
    expect(text).toContain("10% increased maximum Life");
    expect(text).not.toContain("+50 to maximum Life");
  });

  it("shows only the active mastery once a choice is allocated on the node", () => {
    const text = renderMasteryOverlay({ "50": 101 });
    expect(text).toContain("Active mastery:");
    expect(text).toContain("+50 to maximum Life");
    expect(text).not.toContain("Available Mastery options:");
  });
});

describe("reminder_text and flavour_text in TreeTooltip", () => {
  it("renders reminder_text and flavour_text with distinct classes", () => {
    const { container } = render(
      createElement(TreeTooltip, {
        containerSize: { height: 600, width: 800 },
        hover: {
          ...HOVER,
          node: {
            ...HOVER.node,
            flavour_text: ["Forged in the crucible of war."],
            reminder_text: ["(Does not apply to minions)"],
          },
        },
        pathLength: 0,
        preview: undefined,
      }),
    );
    expect(container.querySelector(".tree-tooltip-reminder")?.textContent).toBe(
      "(Does not apply to minions)",
    );
    expect(container.querySelector(".tree-tooltip-flavour")?.textContent).toBe(
      "Forged in the crucible of war.",
    );
  });
});

describe(useNodeDiff, () => {
  it("skips node preview IPC requests while Ctrl+D hides diffs", async () => {
    vi.useFakeTimers();
    const load = vi.fn<() => Promise<NodeDiffPreview>>().mockResolvedValue({
      allocated: true,
      deltas: [{ after: 110, before: 100, delta: 10, stat: "Life" }],
      node_id: 2,
      removed_nodes: [],
    });
    const { result } = renderHook(
      () => useNodeDiff({ canPreview: true, hoveredNodeId: 2, load, revision: 1 }),
      { wrapper: DiffVisibilityProvider },
    );
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(120);
    });
    expect(load).not.toHaveBeenCalled();
    expect(result.current).toBeUndefined();
  });
});
