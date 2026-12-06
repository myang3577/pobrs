// Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { TreeToolbar } from "./TreeToolbar";
import type { TreeToolbarProps } from "./TreeToolbar";
import { createElement } from "react";

function noop(): void {
  // The tests do not use the handlers.
}

function renderToolbar(props: {
  readonly points: number;
  readonly ascendancy: number;
  readonly weaponSet1Nodes?: readonly number[];
  readonly weaponSet2Nodes?: readonly number[];
  readonly search?: Partial<Pick<TreeToolbarProps, "matchCount" | "onNext" | "onPrev" | "query">>;
}): void {
  const { points, ascendancy, weaponSet1Nodes, weaponSet2Nodes, search } = props;
  render(
    createElement(TreeToolbar, {
      allocated: [],
      allocationCounts: { ascendancy, points, total: points + ascendancy },
      matchCount: 0,
      nodes: [],
      onClear: noop,
      onFitAllocated: noop,
      onNext: noop,
      onPrev: noop,
      onQuery: noop,
      onReset: noop,
      onZoomIn: noop,
      onZoomOut: noop,
      query: "",
      weaponSet1Nodes,
      weaponSet2Nodes,
      ...search,
    }),
  );
}

function summaryTexts(): string[] {
  return [...document.querySelectorAll(".tree-points")].map((entry) => entry.textContent ?? "");
}

describe("tree point summary", () => {
  it("shows the passive points and the ascendancy points of a PoE 1 build", () => {
    renderToolbar({ ascendancy: 6, points: 98 });
    expect(summaryTexts()).toStrictEqual(["Allocated: 98", "Ascendancy: 6"]);
  });

  it("hides the ascendancy and weapon set counts when they are zero", () => {
    renderToolbar({ ascendancy: 0, points: 12, weaponSet1Nodes: [], weaponSet2Nodes: [] });
    expect(summaryTexts()).toStrictEqual(["Allocated: 12"]);
    expect(screen.queryByText(/Weapon Set/u)).toBeNull();
  });

  it("shows the weapon set counts of a PoE 2 build and counts paired nodes once", () => {
    renderToolbar({
      ascendancy: 4,
      points: 80,
      weaponSet1Nodes: [1, 2, 3],
      weaponSet2Nodes: [4, 5],
    });
    expect(summaryTexts()).toStrictEqual([
      "Allocated: 78",
      "Ascendancy: 4",
      "Weapon Set 1: 3",
      "Weapon Set 2: 2",
    ]);
  });

  it("shows only the weapon set that has nodes", () => {
    renderToolbar({ ascendancy: 0, points: 5, weaponSet2Nodes: [9] });
    expect(summaryTexts()).toStrictEqual(["Allocated: 5", "Weapon Set 2: 1"]);
  });
});

describe("tree search navigation", () => {
  it("selects the previous and next match with the buttons, Enter, and Shift+Enter", () => {
    const log: string[] = [];
    const search = {
      matchCount: 2,
      onNext: vi.fn<() => void>(() => {
        log.push("next");
      }),
      onPrev: vi.fn<() => void>(() => {
        log.push("prev");
      }),
      query: "life",
    };
    renderToolbar({ ascendancy: 0, points: 0, search });
    const input = screen.getByLabelText("Search nodes");

    fireEvent.click(screen.getByRole("button", { name: "Prev" }));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
    fireEvent.keyDown(input, { key: "a" });

    expect(log).toStrictEqual(["prev", "next", "next", "prev"]);
  });

  it("disables Prev and Next without matches", () => {
    renderToolbar({ ascendancy: 0, points: 0 });
    expect(screen.getByRole("button", { name: "Prev" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("button", { name: "Next" }).hasAttribute("disabled")).toBe(true);
  });
});
