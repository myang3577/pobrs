// Null ascendancy names mirror IPC payloads.
/* oxlint-disable unicorn/no-null */

import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, renderHook } from "@testing-library/react";
import type { TreeNodeView } from "../../../backend/types";
import { useTreeShortcuts } from "./tree-keys";

afterEach(() => {
  vi.restoreAllMocks();
});

function treeNode(
  kind: TreeNodeView["kind"],
  name: string,
  stats: readonly string[],
): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id: 1,
    kind,
    mastery_effects: [],
    name,
    stats,
    unsupported_lines: [],
    x: 0,
    y: 0,
  };
}

/** Hovers `node`, presses Ctrl+C on the page, and returns the copied texts. */
function copiedTexts(node: TreeNodeView): readonly (readonly unknown[])[] {
  const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  const noop = vi.fn<() => void>();
  renderHook(() =>
    useTreeShortcuts({
      hoveredNode: node,
      masteryEffects: {},
      onEscape: noop,
      onFocusSearch: noop,
      onPan: noop,
      onReset: noop,
      onZoomIn: noop,
      onZoomOut: noop,
      timeless: undefined,
    }),
  );
  fireEvent.keyDown(document.body, { ctrlKey: true, key: "c" });
  return writeText.mock.calls;
}

describe("ctrl+C on a hovered passive node", () => {
  it("copies the name and the stat lines like upstream", () => {
    const node = treeNode("notable", "Heart of Oak", ["+10% to maximum Life", "5% more Armour"]);
    expect(copiedTexts(node)).toStrictEqual([
      ["# Heart of Oak\n+10% to maximum Life\n5% more Armour\n"],
    ]);
  });

  it("copies nothing from a jewel socket", () => {
    expect(copiedTexts(treeNode("socket", "Jewel Socket", []))).toStrictEqual([]);
  });
});
