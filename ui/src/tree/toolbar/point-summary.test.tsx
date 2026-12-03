// Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { TreeToolbar } from "./TreeToolbar";
import { createElement } from "react";

function noop(): void {
  // The tests do not use the handlers.
}

function renderToolbar(props: {
  readonly points: number;
  readonly ascendancy: number;
  readonly weaponSet1Nodes?: readonly number[];
  readonly weaponSet2Nodes?: readonly number[];
}): void {
  const { points, ascendancy, weaponSet1Nodes, weaponSet2Nodes } = props;
  render(
    createElement(TreeToolbar, {
      allocated: [],
      allocationCounts: { ascendancy, points, total: points + ascendancy },
      matchCount: 0,
      nodes: [],
      onClear: noop,
      onFitAllocated: noop,
      onNext: noop,
      onQuery: noop,
      onReset: noop,
      onZoomIn: noop,
      onZoomOut: noop,
      query: "",
      weaponSet1Nodes,
      weaponSet2Nodes,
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
