// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { AllocMode, Game, NodeDiffPreview, TreeGraphView } from "../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { COLORS } from "../tree/draw/scene/tree-draw";
import type { FakeCanvas } from "./fake-canvas";
import { REFUND_COLOR } from "../tree/draw/refund";
import { TreeTab } from "../tree/TreeTab";
import { createElement } from "react";
import { fitTransform } from "../tree/tree-geometry";
import { installFakeCanvas } from "./fake-canvas";
import { treeNodeView } from "./fixtures/tree-node";

// A chain 1-2-3-4. Node 1 is allocated.
const TREE: TreeGraphView = {
  edges: [
    [1, 2],
    [2, 3],
    [3, 4],
  ],
  nodes: [1, 2, 3, 4].map((id) => treeNodeView({ id, x: id * 600, y: id * 200 })),
  version: "t",
};

const PREVIEW: NodeDiffPreview = {
  allocated: true,
  deltas: [{ after: 130, before: 100, delta: 30, improved: true, line: "+30 Life", stat: "Life" }],
  node_id: 3,
  removed_nodes: [],
};

function pointOf(id: number, tree: TreeGraphView = TREE): { clientX: number; clientY: number } {
  const view = fitTransform(tree.nodes, { height: 600, width: 800 });
  const target = tree.nodes.find((entry) => entry.id === id);
  return {
    clientX: (target?.x ?? 0) * view.scale + view.offsetX,
    clientY: (target?.y ?? 0) * view.scale + view.offsetY,
  };
}

const MASTERY_TREE: TreeGraphView = {
  edges: [
    [1, 2],
    [2, 3],
  ],
  nodes: [
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 1,
      kind: "normal",
      mastery_effects: [],
      name: "Node 1",
      stats: [],
      unsupported_lines: [],
      x: 600,
      y: 200,
    },
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 2,
      kind: "mastery",
      mastery_effects: [{ id: 101, stats: ["+50 Life"], unsupported_lines: [] }],
      name: "Mastery 2",
      stats: [],
      unsupported_lines: [],
      x: 1200,
      y: 400,
    },
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 3,
      kind: "mastery",
      mastery_effects: [{ id: 102, stats: ["+30 Str"], unsupported_lines: [] }],
      name: "Mastery 3",
      stats: [],
      unsupported_lines: [],
      x: 1800,
      y: 600,
    },
  ],
  version: "t",
};

afterEach(() => {
  vi.useRealTimers();
});

interface Rendered {
  readonly canvas: FakeCanvas;
  readonly allocatePath: ReturnType<
    typeof vi.fn<(nodeIds: readonly number[], weaponSet?: AllocMode) => void>
  >;
  readonly toggleNode: ReturnType<typeof vi.fn<(nodeId: number, weaponSet?: AllocMode) => void>>;
  readonly previewNode: ReturnType<
    typeof vi.fn<(nodeId: number, weaponSet?: AllocMode) => Promise<NodeDiffPreview>>
  >;
  readonly previewPath: ReturnType<
    typeof vi.fn<(nodeIds: readonly number[], weaponSet?: AllocMode) => Promise<NodeDiffPreview>>
  >;
}

function renderTree(game: Game = "poe1", allocated: readonly number[] = [1]): Rendered {
  const canvas = installFakeCanvas();
  const allocatePath = vi.fn<(nodeIds: readonly number[], weaponSet?: AllocMode) => void>();
  const toggleNode = vi.fn<(nodeId: number, weaponSet?: AllocMode) => void>();
  const previewNode = vi.fn<(nodeId: number, weaponSet?: AllocMode) => Promise<NodeDiffPreview>>();
  const previewPath =
    vi.fn<(nodeIds: readonly number[], weaponSet?: AllocMode) => Promise<NodeDiffPreview>>();
  previewNode.mockResolvedValue({ ...PREVIEW, node_id: 2 });
  previewPath.mockResolvedValue(PREVIEW);
  render(
    createElement(TreeTab, {
      allocated,
      buildRevision: 0,
      game,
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

    expect(screen.getByRole("tooltip").textContent).toContain("2 points to node");
    const rings = canvas.rings.filter((ring) => ring.color === COLORS.path);
    expect(rings.length).toBeGreaterThanOrEqual(2);
    await vi.waitFor(() => {
      expect(previewPath).toHaveBeenCalledWith([2, 3], 0);
    });
    await expect(screen.findByText("+30 Life")).resolves.toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("Allocating this node and all nodes leading to it will give you:"),
    ).toBeInstanceOf(HTMLElement);
  });

  it("previews one node with the toggle preview", async () => {
    const { previewNode, previewPath } = renderTree();
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(2));

    expect(screen.getByRole("tooltip").textContent).toContain("1 points to node");
    await vi.waitFor(() => {
      expect(previewNode).toHaveBeenCalledWith(2, 0);
    });
    expect(previewPath).not.toHaveBeenCalled();
  });

  it("allocates the whole path with one click", () => {
    const { allocatePath, toggleNode } = renderTree();
    click(4);
    expect(allocatePath).toHaveBeenCalledExactlyOnceWith([2, 3, 4], 0);
    expect(toggleNode).not.toHaveBeenCalled();
  });

  it("toggles a node next to an allocated node and an allocated node", () => {
    const { allocatePath, toggleNode } = renderTree();
    click(2);
    click(1);
    expect(toggleNode.mock.calls).toStrictEqual([
      [2, 0],
      [1, 0],
    ]);
    expect(allocatePath).not.toHaveBeenCalled();
  });

  it("shows the band of the PoE 2 allocation mode that Alt+wheel steps", () => {
    const { toggleNode } = renderTree("poe2");
    const canvas = screen.getByLabelText("Passive tree");
    expect(screen.queryByRole("status")).toBeNull();

    fireEvent.wheel(canvas, { altKey: true, deltaY: -100 });
    expect(screen.getByRole("status").textContent).toBe("Allocating Weapon set 1 Mode");
    click(2);
    expect(toggleNode).toHaveBeenCalledWith(2, 1);

    fireEvent.wheel(canvas, { altKey: true, deltaY: 100 });
    fireEvent.wheel(canvas, { altKey: true, deltaY: 100 });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("passes the allocation mode of Alt+wheel to previews and path clicks", async () => {
    const { allocatePath, previewPath } = renderTree("poe2");
    const canvas = screen.getByLabelText("Passive tree");
    fireEvent.wheel(canvas, { altKey: true, deltaY: -100 });
    fireEvent.wheel(canvas, { altKey: true, deltaY: -100 });
    fireEvent.wheel(canvas, { altKey: true, deltaY: -100 });
    // The build has two weapon sets, so the third step stays in weapon set 2.
    expect(screen.getByRole("status").textContent).toBe("Allocating Weapon set 2 Mode");
    fireEvent.mouseMove(canvas, pointOf(3));
    await vi.waitFor(() => {
      expect(previewPath).toHaveBeenCalledWith([2, 3], 2);
    });
    click(4);
    expect(allocatePath).toHaveBeenCalledWith([2, 3, 4], 2);
  });

  it("highlights all nodes returned in removed_nodes when hovering an allocated node", async () => {
    const { canvas, previewNode } = renderTree("poe1", [1, 2, 3]);
    previewNode.mockResolvedValue({
      allocated: false,
      deltas: [
        { after: 100, before: 130, delta: -30, improved: false, line: "-30 Life", stat: "Life" },
      ],
      node_id: 2,
      removed_nodes: [2, 3],
    });
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(2));
    await vi.waitFor(() => {
      expect(canvas.rings.filter((ring) => ring.color === REFUND_COLOR)).toHaveLength(2);
    });
  });

  it("shows no path length for an allocated node", () => {
    renderTree();
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(1));
    expect(screen.getByRole("tooltip").textContent).not.toContain("Path:");
  });

  it("skips toggle-unallocate preview on an allocated mastery and ignores unallocated mastery click without a build", async () => {
    vi.useFakeTimers();
    installFakeCanvas();
    const previewNode = vi.fn<(nodeId: number) => Promise<NodeDiffPreview>>();
    const toggleNode = vi.fn<(nodeId: number) => void>();
    const setMastery = vi.fn<(nodeId: number, effectId: number | null) => void>();

    const { rerender } = render(
      createElement(TreeTab, {
        allocated: [1, 2],
        buildRevision: 0,
        game: "poe1",
        hasBuild: true,
        onPreviewNode: previewNode,
        onSetMasteryEffect: setMastery,
        onToggleNode: toggleNode,
        tree: MASTERY_TREE,
      }),
    );
    fireEvent.mouseMove(screen.getByLabelText("Passive tree"), pointOf(2, MASTERY_TREE));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    expect(previewNode).not.toHaveBeenCalled();

    rerender(
      createElement(TreeTab, {
        allocated: [1],
        buildRevision: 1,
        game: "poe1",
        hasBuild: false,
        onPreviewNode: previewNode,
        onSetMasteryEffect: setMastery,
        onToggleNode: toggleNode,
        tree: MASTERY_TREE,
      }),
    );
    const canvasEl = screen.getByLabelText("Passive tree");
    fireEvent.mouseDown(canvasEl, { ...pointOf(2, MASTERY_TREE), button: 0 });
    fireEvent.mouseUp(canvasEl, { ...pointOf(2, MASTERY_TREE), button: 0 });
    expect(toggleNode).not.toHaveBeenCalled();
    expect(screen.queryByRole("complementary")).toBeNull();
  });
});
