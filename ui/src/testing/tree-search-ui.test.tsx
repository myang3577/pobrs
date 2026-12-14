// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Test bodies read as one sequence of user steps.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { COLORS } from "../tree/draw/scene/tree-draw";
import type { FakeCanvas } from "./fake-canvas";
import type { TreeGraphView } from "../backend/types";
import { TreeTab } from "../tree/TreeTab";
import { createElement } from "react";
import { installFakeCanvas } from "./fake-canvas";

const TREE: TreeGraphView = {
  edges: [],
  nodes: [
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 1,
      kind: "normal",
      mastery_effects: [],
      name: "Heart of Oak",
      stats: ["+10% to maximum Life"],
      unsupported_lines: [],
      x: -2000,
      y: 0,
    },
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 2,
      kind: "notable",
      mastery_effects: [],
      name: "Life Anchor",
      stats: ["Life on Kill"],
      unsupported_lines: [],
      x: 0,
      y: 900,
    },
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 4,
      kind: "normal",
      mastery_effects: [],
      name: "Fire Walker",
      stats: ["Fire Damage"],
      unsupported_lines: [],
      x: 0,
      y: -900,
    },
    {
      ascendancy: false,
      ascendancy_name: null,
      granted_skills: [],
      id: 3,
      kind: "normal",
      mastery_effects: [],
      name: "Life Flow",
      stats: ["Life Regeneration"],
      unsupported_lines: [],
      x: 2000,
      y: -900,
    },
  ],
  version: "t",
};

function renderTree(): FakeCanvas {
  const canvas = installFakeCanvas();
  render(
    createElement(TreeTab, {
      allocated: [],
      buildRevision: 0,
      game: "poe1",
      hasBuild: true,
      onPreviewNode: undefined,
      onToggleNode: vi.fn<(nodeId: number) => void>(),
      tree: TREE,
    }),
  );
  return canvas;
}

function ringsOf(canvas: FakeCanvas, color: string, from = 0): FakeCanvas["rings"] {
  return canvas.rings.slice(from).filter((ring) => ring.color === color);
}

/** Presses Enter in the search. Returns the rings of the redraw. The canvas is 800x600. */
function pressNext(canvas: FakeCanvas): string {
  const before = canvas.rings.length;
  fireEvent.keyDown(screen.getByRole("searchbox"), { key: "Enter" });
  const current = ringsOf(canvas, COLORS.matchCurrent, before);
  expect(current.map(({ x, y }) => [x, y])).toStrictEqual([[400, 300]]);
  return JSON.stringify(canvas.rings.slice(before));
}

describe("tree search bar", () => {
  it("highlights the matches", () => {
    const canvas = renderTree();
    const search = screen.getByPlaceholderText("Search");
    expect(ringsOf(canvas, COLORS.match)).toHaveLength(0);

    fireEvent.change(search, { target: { value: "life" } });
    expect(ringsOf(canvas, COLORS.match, canvas.rings.length - 3)).toHaveLength(3);
  });

  it("clears the search and the highlight with Escape on the tree", () => {
    const canvas = renderTree();
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "life" } });
    const before = canvas.rings.length;
    fireEvent.keyDown(screen.getByLabelText("Passive tree"), { key: "Escape" });
    expect(screen.getByRole<HTMLInputElement>("searchbox").value).toBe("");
    expect(ringsOf(canvas, COLORS.match, before)).toHaveLength(0);
  });

  it("centers the canvas on each match in turn with Enter, and wraps around", () => {
    const canvas = renderTree();
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "life" } });
    expect(ringsOf(canvas, COLORS.matchCurrent)).toHaveLength(0);

    const rounds = [pressNext(canvas), pressNext(canvas), pressNext(canvas), pressNext(canvas)];
    expect(new Set(rounds.slice(0, 3)).size).toBe(3);
    expect(rounds[3]).toBe(rounds[0]);
  });

  it("centers a match for the real canvas size when Enter comes right after the tree mounts", () => {
    const width = vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1000);
    const height = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(700);
    try {
      const canvas = renderTree();
      fireEvent.change(screen.getByRole("searchbox"), { target: { value: "anchor" } });
      fireEvent.keyDown(screen.getByRole("searchbox"), { key: "Enter" });
      const current = ringsOf(canvas, COLORS.matchCurrent).at(-1);
      expect([current?.x, current?.y]).toStrictEqual([500, 350]);
    } finally {
      width.mockRestore();
      height.mockRestore();
    }
  });
});
