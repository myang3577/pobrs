// Test bodies read as one sequence of user steps.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { NodeDiffPreview, TreeGraphView } from "../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { COLORS } from "../tree/tree-draw";
import type { FakeCanvas } from "./fake-canvas";
import { TreeTab } from "../tree/TreeTab";
import { createElement } from "react";
import { fitTransform } from "../tree/tree-geometry";
import { installFakeCanvas } from "./fake-canvas";

// A chain 1-2-3-4. Node 1 is allocated.
const TREE: TreeGraphView = {
  edges: [
    [1, 2],
    [2, 3],
    [3, 4],
  ],
  nodes: [1, 2, 3, 4].map((id) => ({
    ascendancy: false,
    id,
    kind: "normal",
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    x: id * 600,
    y: id * 200,
  })),
  version: "t",
};

const PREVIEW: NodeDiffPreview = {
  allocated: true,
  deltas: [{ after: 130, before: 100, delta: 30, stat: "Life" }],
  node_id: 3,
};

function pointOf(id: number): { clientX: number; clientY: number } {
  const view = fitTransform(TREE.nodes, { height: 600, width: 800 });
  const target = TREE.nodes.find((entry) => entry.id === id);
  return {
    clientX: (target?.x ?? 0) * view.scale + view.offsetX,
    clientY: (target?.y ?? 0) * view.scale + view.offsetY,
  };
}

interface Rendered {
  readonly canvas: FakeCanvas;
  readonly allocatePath: ReturnType<typeof vi.fn<(nodeIds: readonly number[]) => void>>;
  readonly toggleNode: ReturnType<typeof vi.fn<(nodeId: number) => void>>;
  readonly previewNode: ReturnType<typeof vi.fn<(nodeId: number) => Promise<NodeDiffPreview>>>;
  readonly previewPath: ReturnType<
    typeof vi.fn<(nodeIds: readonly number[]) => Promise<NodeDiffPreview>>
  >;
}

function renderTree(): Rendered {
  const canvas = installFakeCanvas();
  const allocatePath = vi.fn<(nodeIds: readonly number[]) => void>();
  const toggleNode = vi.fn<(nodeId: number) => void>();
  const previewNode = vi.fn<(nodeId: number) => Promise<NodeDiffPreview>>();
  const previewPath = vi.fn<(nodeIds: readonly number[]) => Promise<NodeDiffPreview>>();
  previewNode.mockResolvedValue({ ...PREVIEW, node_id: 2 });
  previewPath.mockResolvedValue(PREVIEW);
  render(
    createElement(TreeTab, {
      allocated: [1],
      buildRevision: 0,
      hasBuild: true,
      onAllocatePath: allocatePath,
      onPreviewNode: previewNode,
      onPreviewPath: previewPath,
      onToggleNode: toggleNode,
      tree: TREE,
    }),
  );
  return { allocatePath, canvas, previewNode, previewPath, toggleNode };
}

function click(id: number): void {
  const canvas = screen.getByLabelText("Passive tree");
  fireEvent.mouseDown(canvas, pointOf(id));
  fireEvent.mouseUp(canvas, pointOf(id));
}

describe("tree path allocation", () => {
  it("highlights the path and shows its length and combined stat diff on hover", async () => {
    const { canvas, previewPath } = renderTree();
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(3));

    expect(screen.getByRole("tooltip").textContent).toContain("Path: 2 points");
    const rings = canvas.rings.filter((ring) => ring.color === COLORS.path);
    expect(rings.length).toBeGreaterThanOrEqual(2);
    await vi.waitFor(() => {
      expect(previewPath).toHaveBeenCalledWith([2, 3]);
    });
    await expect(screen.findByText("+30 Life")).resolves.toBeInstanceOf(HTMLElement);
    expect(screen.getByText("Allocate:")).toBeInstanceOf(HTMLElement);
  });

  it("previews one node with the toggle preview", async () => {
    const { previewNode, previewPath } = renderTree();
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(2));

    expect(screen.getByRole("tooltip").textContent).toContain("Path: 1 point");
    await vi.waitFor(() => {
      expect(previewNode).toHaveBeenCalledWith(2);
    });
    expect(previewPath).not.toHaveBeenCalled();
  });

  it("allocates the whole path with one click", () => {
    const { allocatePath, toggleNode } = renderTree();
    click(4);
    expect(allocatePath).toHaveBeenCalledExactlyOnceWith([2, 3, 4]);
    expect(toggleNode).not.toHaveBeenCalled();
  });

  it("toggles a node next to an allocated node and an allocated node", () => {
    const { allocatePath, toggleNode } = renderTree();
    click(2);
    click(1);
    expect(toggleNode.mock.calls).toStrictEqual([[2], [1]]);
    expect(allocatePath).not.toHaveBeenCalled();
  });

  it("shows no path length for an allocated node", () => {
    renderTree();
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(1));
    expect(screen.getByRole("tooltip").textContent).not.toContain("Path:");
  });
});
