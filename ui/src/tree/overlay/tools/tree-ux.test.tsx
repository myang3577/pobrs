// Test fixtures use numeric coordinates and JSON null payloads.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MasterySelector } from "../MasterySelector";
import type { NodeDiffPreview } from "../../../backend/types";
import { TreeOverlay } from "../TreeOverlay";
import { createDeferred } from "../../../testing/test-support";
import { createElement } from "react";

const SOCKET_HOVER = {
  node: {
    ascendancy: false,
    ascendancy_name: null,
    id: 70,
    kind: "socket" as const,
    mastery_effects: [],
    name: "Jewel Socket",
    stats: [],
    x: 0,
    y: 0,
  },
  point: { x: 40, y: 40 },
};

const JEWEL_RAW = [
  "Rarity: RARE",
  "Viper Gaze",
  "Crimson Jewel",
  "Implicits: 0",
  "+15 to Strength",
  "7% increased maximum Life",
].join("\n");

function noop(): void {
  // Unused handler in overlay unit test.
}

describe("socket jewel tooltip and Shift/Ctrl tooltip hiding", () => {
  it("renders socketed jewel ItemCard and tip when hovering a socketed jewel", () => {
    render(
      createElement(TreeOverlay, {
        containerSize: { height: 600, width: 800 },
        hover: SOCKET_HOVER,
        jewelItems: [{ id: 5, raw: JEWEL_RAW, title: "Viper Gaze, Crimson Jewel" }],
        jewelSockets: [
          { item_id: 5, item_title: "Viper Gaze", node_id: 70, node_name: "Jewel Socket" },
        ],
        masteryEffects: {},
        onCloseMastery: noop,
        onSetMasteryEffect: undefined,
        onUnallocateMastery: noop,
        pathLength: 0,
        preview: undefined,
        selectedMastery: undefined,
      }),
    );
    const tip = screen.getByRole("tooltip");
    expect(tip.querySelector(".item-card")).not.toBeNull();
    expect(tip.textContent).toContain("Viper Gaze");
    expect(tip.textContent).toContain("7% increased maximum Life");
    expect(tip.textContent).toContain(
      "Right-click socket to change jewel · Hold Shift/Ctrl to hide",
    );
  });

  it("hides TreeTooltip while Shift or Control is held and restores on keyup or blur", () => {
    render(
      createElement(TreeOverlay, {
        containerSize: { height: 600, width: 800 },
        hover: SOCKET_HOVER,
        masteryEffects: {},
        onCloseMastery: noop,
        onSetMasteryEffect: undefined,
        onUnallocateMastery: noop,
        pathLength: 0,
        preview: undefined,
        selectedMastery: undefined,
      }),
    );
    expect(screen.queryByRole("tooltip")).not.toBeNull();

    act(() => {
      globalThis.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift", shiftKey: true }));
    });
    expect(screen.queryByRole("tooltip")).toBeNull();

    act(() => {
      globalThis.dispatchEvent(new KeyboardEvent("keyup", { key: "Shift", shiftKey: false }));
    });
    expect(screen.queryByRole("tooltip")).not.toBeNull();

    act(() => {
      globalThis.dispatchEvent(new KeyboardEvent("keydown", { ctrlKey: true, key: "Control" }));
    });
    expect(screen.queryByRole("tooltip")).toBeNull();

    act(() => {
      globalThis.dispatchEvent(new FocusEvent("blur"));
    });
    expect(screen.queryByRole("tooltip")).not.toBeNull();
  });
});

const LIFE_MASTERY_NODE = {
  ascendancy: false,
  ascendancy_name: null,
  id: 50,
  kind: "mastery" as const,
  mastery_effects: [
    { id: 901, stats: ["+50 to maximum Life"] },
    { id: 902, stats: ["+30 to Strength"] },
  ],
  name: "Life Mastery",
  stats: [],
  x: 10,
  y: 20,
};

describe("mastery option hover stat-diff preview", () => {
  it("debounces previewEffect on hover/focus and drops stale responses", async () => {
    vi.useFakeTimers();
    try {
      const slow = createDeferred<NodeDiffPreview>();
      const fast = createDeferred<NodeDiffPreview>();
      const previewEffect = vi
        .fn<(nodeId: number, effectId: number) => Promise<NodeDiffPreview>>()
        .mockImplementationOnce(async () => slow.promise)
        .mockImplementationOnce(async () => fast.promise);

      render(
        createElement(MasterySelector, {
          activeEffectId: undefined,
          node: LIFE_MASTERY_NODE,
          onClose: vi.fn<() => void>(),
          onSelectEffect: vi.fn<() => void>(),
          onUnallocate: vi.fn<() => void>(),
          previewEffect,
        }),
      );

      const lifeButton = screen.getByRole("button", { name: "+50 to maximum Life" });
      const strButton = screen.getByRole("button", { name: "+30 to Strength" });

      fireEvent.mouseEnter(lifeButton);
      act(() => {
        vi.advanceTimersByTime(100);
      });
      expect(previewEffect).toHaveBeenCalledWith(50, 901);

      fireEvent.mouseLeave(lifeButton);
      fireEvent.focus(strButton);
      act(() => {
        vi.advanceTimersByTime(100);
      });
      expect(previewEffect).toHaveBeenCalledWith(50, 902);

      await act(async () => {
        fast.resolve({
          allocated: true,
          deltas: [{ after: 250, before: 220, delta: 30, stat: "Str" }],
          node_id: 50,
          removed_nodes: [],
        });
        await fast.promise;
      });
      expect(screen.getByText(/\+30 Strength/u)).toBeInstanceOf(HTMLElement);

      await act(async () => {
        slow.resolve({
          allocated: true,
          deltas: [{ after: 4270, before: 4220, delta: 50, stat: "Life" }],
          node_id: 50,
          removed_nodes: [],
        });
        await slow.promise;
      });
      expect(screen.queryByText(/\+50 Life/u)).toBeNull();
      expect(screen.getByText(/\+30 Strength/u)).toBeInstanceOf(HTMLElement);
    } finally {
      vi.useRealTimers();
    }
  });
});
