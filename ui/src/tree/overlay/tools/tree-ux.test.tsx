// Test fixtures use numeric coordinates and JSON null payloads.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type { JewelItemView, NodeDiffPreview, TreeJewelSocketView } from "../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { createDeferred, statChange } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import type { JSX } from "react";
import { MasterySelector } from "../MasterySelector";
import { TreeOverlay } from "../TreeOverlay";
import { TreeTooltip } from "../tooltip/TreeTooltip";
import { createElement } from "react";
import { treeNodeView } from "../../../testing/fixtures/tree-node";

const SOCKET_HOVER = {
  node: treeNodeView({ id: 70, kind: "socket", name: "Jewel Socket" }),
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

const JEWEL_ITEMS: readonly JewelItemView[] = [
  { id: 5, raw: JEWEL_RAW, title: "Viper Gaze, Crimson Jewel" },
];

const FILLED_SOCKET: readonly TreeJewelSocketView[] = [
  { item_id: 5, item_title: "Viper Gaze", node_id: 70, node_name: "Jewel Socket" },
];

const EMPTY_ALLOCATED_SOCKET: readonly TreeJewelSocketView[] = [
  { item_id: null, item_title: null, node_id: 70, node_name: "Jewel Socket" },
];

function noop(): void {
  // Unused handler in overlay unit test.
}

interface OverlayTestOptions {
  readonly jewelItems?: readonly JewelItemView[];
  readonly jewelSockets?: readonly TreeJewelSocketView[];
  readonly onSetTreeJewel?: () => void;
  readonly pathLength?: number;
}

function socketOverlay(options: OverlayTestOptions = {}): JSX.Element {
  return createElement(TreeOverlay, {
    containerSize: { height: 600, width: 800 },
    hover: SOCKET_HOVER,
    jewelItems: options.jewelItems,
    jewelSockets: options.jewelSockets,
    masteryEffects: {},
    onCloseMastery: noop,
    onSetMasteryEffect: undefined,
    onSetTreeJewel: options.onSetTreeJewel,
    onUnallocateMastery: noop,
    pathLength: options.pathLength ?? 0,
    preview: undefined,
    selectedMastery: undefined,
  });
}

describe("socket jewel tooltip and Shift/Ctrl tooltip hiding", () => {
  it("renders socketed jewel ItemCard and gates the right-click tip by edit capability", () => {
    const { rerender } = render(
      socketOverlay({
        jewelItems: JEWEL_ITEMS,
        jewelSockets: FILLED_SOCKET,
        onSetTreeJewel: noop,
      }),
    );
    const tip = screen.getByRole("tooltip");
    expect(tip.querySelector(".item-card")).not.toBeNull();
    expect(tip.textContent).toContain("Viper Gaze");
    expect(tip.textContent).toContain(
      "Tip: Right click this socket to choose the jewel for this socket." +
        "Tip: Hold Shift or Ctrl to hide this tooltip.",
    );

    rerender(socketOverlay({ jewelItems: JEWEL_ITEMS, jewelSockets: FILLED_SOCKET }));
    const readOnlyText = screen.getByRole("tooltip").textContent;
    expect(readOnlyText).toContain("Tip: Hold Shift or Ctrl to hide this tooltip.");
    expect(readOnlyText).not.toContain("Right click this socket");
  });

  it("shows the jewel tip on allocated empty sockets only when editable", () => {
    const { rerender } = render(
      socketOverlay({ jewelItems: [], jewelSockets: EMPTY_ALLOCATED_SOCKET, onSetTreeJewel: noop }),
    );
    expect(screen.getByRole("tooltip").textContent).toContain("Right click this socket");

    rerender(socketOverlay({ jewelItems: [], jewelSockets: EMPTY_ALLOCATED_SOCKET }));
    expect(screen.getByRole("tooltip").textContent).not.toContain("Right click this socket");

    rerender(
      socketOverlay({ jewelItems: [], jewelSockets: [], onSetTreeJewel: noop, pathLength: 1 }),
    );
    expect(screen.getByRole("tooltip").textContent).not.toContain("Right click this socket");
  });

  it("re-clamps TreeTooltip position when ResizeObserver reports a taller tooltip", () => {
    let onResize: ResizeObserverCallback = noop;
    class FakeResizeObserver {
      constructor(notify: ResizeObserverCallback) {
        onResize = notify;
      }
      disconnect = noop;
      observe = noop;
      unobserve = noop;
    }
    const previousObserver = globalThis.ResizeObserver;
    Object.defineProperty(globalThis, "ResizeObserver", {
      configurable: true,
      value: FakeResizeObserver,
    });
    try {
      render(
        createElement(TreeTooltip, {
          containerSize: { height: 300, width: 400 },
          hover: { ...SOCKET_HOVER, point: { x: 40, y: 200 } },
          pathLength: 0,
          preview: undefined,
          socketedJewel: { id: 1, raw: JEWEL_RAW, title: "Jewel" },
        }),
      );
      const tip = screen.getByRole("tooltip");
      Object.defineProperty(tip, "offsetWidth", { configurable: true, value: 240 });
      Object.defineProperty(tip, "offsetHeight", { configurable: true, value: 220 });
      act(() => {
        onResize([], new FakeResizeObserver(noop));
      });
      expect(Number(tip.style.top.replace("px", ""))).toBeLessThanOrEqual(80);
    } finally {
      Object.defineProperty(globalThis, "ResizeObserver", {
        configurable: true,
        value: previousObserver,
      });
    }
  });

  it("hides TreeTooltip while Shift or Control is held and restores on keyup or blur", () => {
    render(socketOverlay());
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

const LIFE_MASTERY_NODE = treeNodeView({
  id: 50,
  kind: "mastery",
  mastery_effects: [
    { id: 901, stats: ["+50 to maximum Life"], unsupported_lines: [] },
    { id: 902, stats: ["+30 to Strength"], unsupported_lines: [] },
  ],
  name: "Life Mastery",
  x: 10,
  y: 20,
});

type PreviewFn = (nodeId: number, effectId: number) => Promise<NodeDiffPreview>;

function masteryElement(activeEffectId: number | undefined, previewEffect: PreviewFn): JSX.Element {
  return createElement(MasterySelector, {
    activeEffectId,
    node: LIFE_MASTERY_NODE,
    onClose: noop,
    onSelectEffect: noop,
    onUnallocate: noop,
    previewEffect,
  });
}

function lifePreview(before: number, after: number): NodeDiffPreview {
  return {
    allocated: true,
    deltas: [statChange("Life", before, after)],
    node_id: 50,
    removed_nodes: [],
  };
}

describe("mastery option hover stat-diff preview", () => {
  it("debounces previewEffect on hover/focus and drops stale responses", async () => {
    vi.useFakeTimers();
    try {
      const slow = createDeferred<NodeDiffPreview>();
      const fast = createDeferred<NodeDiffPreview>();
      const previewEffect = vi
        .fn<PreviewFn>()
        .mockImplementationOnce(async () => slow.promise)
        .mockImplementationOnce(async () => fast.promise);

      render(masteryElement(undefined, previewEffect));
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
          deltas: [statChange("Str", 220, 250)],
          node_id: 50,
          removed_nodes: [],
        });
        await fast.promise;
      });
      const preview = screen.getByText(/\+30 Str/u).closest(".mastery-option-preview");
      expect(preview?.firstElementChild?.textContent).toBe("Reallocating this node will give you:");

      await act(async () => {
        slow.resolve(lifePreview(4220, 4270));
        await slow.promise;
      });
      expect(screen.queryByText(/\+50 Life/u)).toBeNull();
      expect(screen.getByText(/\+30 Str/u)).toBeInstanceOf(HTMLElement);
    } finally {
      vi.useRealTimers();
    }
  });

  it("clears stale hover diff immediately when the hovered effect becomes active", async () => {
    vi.useFakeTimers();
    try {
      const previewEffect = vi
        .fn<PreviewFn>()
        .mockResolvedValueOnce(lifePreview(4220, 4270))
        .mockResolvedValueOnce(lifePreview(4270, 4220));

      const { rerender } = render(masteryElement(undefined, previewEffect));
      fireEvent.mouseEnter(screen.getByRole("button", { name: "+50 to maximum Life" }));
      await act(async () => {
        vi.advanceTimersByTime(100);
        await Promise.resolve();
      });
      expect(screen.getByText(/\+50 Life/u)).toBeInstanceOf(HTMLElement);

      rerender(masteryElement(901, previewEffect));
      expect(screen.queryByText(/\+50 Life/u)).toBeNull();

      rerender(masteryElement(902, previewEffect));
      expect(screen.queryByText(/\+50 Life/u)).toBeNull();
      await act(async () => {
        vi.advanceTimersByTime(100);
        await Promise.resolve();
      });
      expect(previewEffect).toHaveBeenCalledTimes(2);
      expect(screen.getByText(/-50 Life/u)).toBeInstanceOf(HTMLElement);
    } finally {
      vi.useRealTimers();
    }
  });
});
