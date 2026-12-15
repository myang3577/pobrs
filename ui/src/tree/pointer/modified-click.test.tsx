// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Test fixtures use numeric coordinates and JSON null payloads.
/* oxlint-disable eslint/no-magic-numbers */

import type { AllocMode, Game, TreeGraphView, TreeNodeView } from "../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TreeCanvas } from "../TreeCanvas";
import { createElement } from "react";
import { fitTransform } from "../tree-geometry";
import { treeNodeView } from "../../testing/fixtures/tree-node";

function node(id: number, x: number, y: number): TreeNodeView {
  return treeNodeView({ id, stats: [`stat of ${id}`], x, y });
}

// Allocated 1. The short route 1-2-3 and the long route 1-4-5-3.
const GRAPH: TreeGraphView = {
  edges: [
    [1, 2],
    [2, 3],
    [1, 4],
    [4, 5],
    [5, 3],
  ],
  nodes: [node(1, 0, 0), node(2, 400, 0), node(3, 800, 0), node(4, 200, 400), node(5, 600, 400)],
  version: "3_30",
};

function pointOf(id: number): { readonly clientX: number; readonly clientY: number } {
  const view = fitTransform(GRAPH.nodes, { height: 600, width: 800 });
  const target = GRAPH.nodes.find((each) => each.id === id);
  return {
    clientX: (target?.x ?? 0) * view.scale + view.offsetX,
    clientY: (target?.y ?? 0) * view.scale + view.offsetY,
  };
}

interface Handlers {
  readonly onAllocatePath: (nodeIds: readonly number[], weaponSet: AllocMode) => void;
  readonly onToggleNode: (nodeId: number, weaponSet: AllocMode) => void;
}

function renderCanvas(game: Game, weaponSetCount?: number): Handlers {
  const handlers: Handlers = {
    onAllocatePath: vi.fn<Handlers["onAllocatePath"]>(),
    onToggleNode: vi.fn<Handlers["onToggleNode"]>(),
  };
  render(
    createElement(TreeCanvas, {
      allocated: [1],
      game,
      hasBuild: true,
      tree: GRAPH,
      weaponSetCount,
      ...handlers,
    }),
  );
  return handlers;
}

function click(canvas: HTMLElement, point: object, init: object = {}): void {
  fireEvent.mouseDown(canvas, { ...point, button: 0, ...init });
  fireEvent.mouseUp(canvas, { ...point, button: 0, ...init });
}

/** Holds Shift and moves the pointer over `ids`, which traces a path. */
function traceWithShift(ids: readonly number[]): HTMLElement {
  const canvas = screen.getByLabelText("Passive tree");
  act(() => {
    fireEvent.keyDown(globalThis.window, { key: "Shift", shiftKey: true });
  });
  for (const id of ids) {
    fireEvent.mouseMove(canvas, pointOf(id));
  }
  return canvas;
}

describe("modified clicks on the tree", () => {
  it("zooms about the pointer with Ctrl-click and does not allocate", async () => {
    const handlers = renderCanvas("poe1");
    const canvas = screen.getByLabelText("Passive tree");
    const far = pointOf(5);

    fireEvent.mouseMove(canvas, far);
    expect(screen.getByRole("tooltip").textContent).toContain("Node 5");
    click(canvas, pointOf(1), { ctrlKey: true });
    await vi.waitFor(() => {
      fireEvent.mouseMove(canvas, far);
      expect(screen.queryByRole("tooltip")).toBeNull();
    });
    // Ctrl-right-click zooms back out about the same point.
    fireEvent.mouseDown(canvas, { ...pointOf(1), button: 2, ctrlKey: true });
    fireEvent.contextMenu(canvas, { ...pointOf(1), ctrlKey: true });
    fireEvent.mouseUp(canvas, { ...pointOf(1), button: 2, ctrlKey: true });
    await vi.waitFor(() => {
      fireEvent.mouseMove(canvas, far);
      expect(screen.getByRole("tooltip").textContent).toContain("Node 5");
    });

    expect(handlers.onToggleNode).not.toHaveBeenCalled();
    expect(handlers.onAllocatePath).not.toHaveBeenCalled();
  });

  it("allocates in weapon set 1, 2, or 3 with PoE 2 Ctrl+Shift-click", () => {
    const handlers = renderCanvas("poe2", 3);
    const canvas = screen.getByLabelText("Passive tree");

    click(canvas, pointOf(2), { ctrlKey: true, shiftKey: true });
    fireEvent.mouseDown(canvas, { ...pointOf(3), button: 2, ctrlKey: true, shiftKey: true });
    fireEvent.mouseUp(canvas, { ...pointOf(3), button: 2, ctrlKey: true, shiftKey: true });
    fireEvent.mouseDown(canvas, { ...pointOf(4), button: 1, ctrlKey: true, shiftKey: true });
    fireEvent.mouseUp(canvas, { ...pointOf(4), button: 1, ctrlKey: true, shiftKey: true });

    expect(handlers.onToggleNode).toHaveBeenCalledWith(2, 1);
    expect(handlers.onAllocatePath).toHaveBeenCalledWith([2, 3], 2);
    expect(handlers.onToggleNode).toHaveBeenCalledWith(4, 3);
  });

  it("allocates the path that the user traces with Shift held", () => {
    const handlers = renderCanvas("poe1");
    const canvas = traceWithShift([4, 5, 3]);
    expect(screen.getByRole("tooltip").textContent).toContain("3 nodes in trace path");
    // Node 1 is not next to the end of the trace, so it shows no tooltip.
    fireEvent.mouseMove(canvas, pointOf(1));
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseMove(canvas, pointOf(3));
    click(canvas, pointOf(3), { shiftKey: true });

    expect(handlers.onAllocatePath).toHaveBeenCalledWith([4, 5, 3], 0);
    act(() => {
      fireEvent.keyUp(globalThis.window, { key: "Shift", shiftKey: false });
    });
    fireEvent.mouseMove(canvas, pointOf(3));
    expect(screen.getByRole("tooltip").textContent).toContain("2 points to node");
  });

  it("ignores a click off the end of the Shift trace", () => {
    const handlers = renderCanvas("poe1");
    const canvas = traceWithShift([4, 5, 3]);
    click(canvas, pointOf(1), { shiftKey: true });

    expect(handlers.onToggleNode).not.toHaveBeenCalled();
    expect(handlers.onAllocatePath).not.toHaveBeenCalled();
  });
});
