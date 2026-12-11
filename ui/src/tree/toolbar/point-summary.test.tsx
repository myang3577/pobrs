// Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { currentBuild, openTab, renderLoadedPoe1 } from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { AllocationCounts } from "../../backend/types";
import { PointSummary } from "./PointSummary";
import { TreeToolbar } from "./TreeToolbar";
import type { TreeToolbarProps } from "./TreeToolbar";
import { createElement } from "react";
import { installFakeCanvas } from "../../testing/fake-canvas";

function noop(): void {
  // The tests do not use the handlers.
}

function renderSummary(props: {
  readonly points: number;
  readonly ascendancy: number;
  readonly budgets?: Partial<AllocationCounts>;
  readonly weaponSet1Nodes?: readonly number[];
  readonly weaponSet2Nodes?: readonly number[];
}): void {
  const { points, ascendancy, budgets, weaponSet1Nodes, weaponSet2Nodes } = props;
  const counts: AllocationCounts = {
    ascendancy,
    budget_points: points,
    max_ascendancy: 0,
    max_points: 0,
    points,
    total: points + ascendancy,
    ...budgets,
  };
  render(
    createElement(PointSummary, {
      counts,
      weaponSet1: weaponSet1Nodes?.length ?? 0,
      weaponSet2: weaponSet2Nodes?.length ?? 0,
    }),
  );
}

function renderToolbar(
  search: Pick<TreeToolbarProps, "matchCount" | "onNext" | "onPrev" | "query">,
): void {
  render(
    createElement(TreeToolbar, {
      allocated: [],
      nodes: [],
      onClear: noop,
      onFitAllocated: noop,
      onQuery: noop,
      onReset: noop,
      onZoomIn: noop,
      onZoomOut: noop,
      ...search,
    }),
  );
}

function summaryTexts(): string[] {
  return [...document.querySelectorAll(".tree-points")].map((entry) => entry.textContent ?? "");
}

function overTexts(): string[] {
  return [...document.querySelectorAll(".point-summary-over")].map(
    (entry) => entry.textContent ?? "",
  );
}

describe("tree point summary", () => {
  it("shows the passive points and the ascendancy points of a PoE 1 build", () => {
    renderSummary({ ascendancy: 6, points: 98 });
    expect(summaryTexts()).toStrictEqual(["Allocated: 98", "Ascendancy: 6"]);
  });

  it("hides the ascendancy and weapon set counts when they are zero", () => {
    renderSummary({ ascendancy: 0, points: 12, weaponSet1Nodes: [], weaponSet2Nodes: [] });
    expect(summaryTexts()).toStrictEqual(["Allocated: 12"]);
    expect(screen.queryByText(/Weapon Set/u)).toBeNull();
  });

  it("shows the weapon set counts of a PoE 2 build and counts paired nodes once", () => {
    renderSummary({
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
    renderSummary({ ascendancy: 0, points: 5, weaponSet2Nodes: [9] });
    expect(summaryTexts()).toStrictEqual(["Allocated: 5", "Weapon Set 2: 1"]);
  });
});

describe("tree point budgets", () => {
  it("shows the PoE 1 passive and ascendancy budgets within the limits", () => {
    renderSummary({
      ascendancy: 8,
      budgets: { budget_points: 115, max_ascendancy: 8, max_points: 123 },
      points: 115,
    });
    expect(summaryTexts()).toStrictEqual(["Allocated: 115 / 123", "Ascendancy: 8 / 8"]);
    expect(overTexts()).toStrictEqual([]);
  });

  it("marks the passive and ascendancy counts over their budgets in red", () => {
    renderSummary({
      ascendancy: 10,
      budgets: { budget_points: 125, max_ascendancy: 8, max_points: 123 },
      points: 125,
    });
    expect(overTexts()).toStrictEqual(["Allocated: 125 / 123", "Ascendancy: 10 / 8"]);
  });

  it("shows the PoE 2 weapon set budgets and marks a set over its budget", () => {
    renderSummary({
      ascendancy: 0,
      budgets: {
        budget_points: 100,
        max_ascendancy: 8,
        max_points: 123,
        weapon_sets: { max: 24, set1: 25, set2: 3 },
      },
      points: 103,
    });
    expect(summaryTexts()).toStrictEqual([
      "Allocated: 100 / 123",
      "Weapon Set 1: 25 / 24",
      "Weapon Set 2: 3 / 24",
    ]);
    expect(overTexts()).toStrictEqual(["Weapon Set 1: 25 / 24"]);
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
    renderToolbar(search);
    const input = screen.getByLabelText("Search nodes");

    fireEvent.click(screen.getByRole("button", { name: "Prev" }));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
    fireEvent.keyDown(input, { key: "a" });

    expect(log).toStrictEqual(["prev", "next", "next", "prev"]);
  });

  it("disables Prev and Next without matches", () => {
    renderToolbar({ matchCount: 0, onNext: noop, onPrev: noop, query: "" });
    expect(screen.getByRole("button", { name: "Prev" }).hasAttribute("disabled")).toBe(true);
    expect(screen.getByRole("button", { name: "Next" }).hasAttribute("disabled")).toBe(true);
  });
});

describe("tree reset", () => {
  it("resets the tree after the inline confirm step, and undo restores it", async () => {
    installFakeCanvas();
    const client = await renderLoadedPoe1();
    openTab("Tree");
    const before = await currentBuild(client);
    fireEvent.click(await screen.findByRole("button", { name: "Reset Tree" }));
    expect(screen.getByText("Ctrl+Z undoes the reset.")).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByRole("button", { name: "Confirm reset tree" }));
    await vi.waitFor(async () => {
      const reset = await currentBuild(client);
      expect(reset.allocated_nodes).toStrictEqual([1]);
    });
    const restored = await client.undoBuild();
    expect(restored.allocated_nodes).toStrictEqual(before.allocated_nodes);
  });

  it("clears armed Reset Tree confirmation when switching tree specs", async () => {
    installFakeCanvas();
    await renderLoadedPoe1();
    openTab("Tree");
    fireEvent.click(await screen.findByRole("button", { name: "Reset Tree" }));
    expect(screen.getByRole("button", { name: "Confirm reset tree" })).toBeInstanceOf(
      HTMLButtonElement,
    );

    fireEvent.click(screen.getByRole("button", { name: "New Tree Spec" }));
    await vi.waitFor(() => {
      expect(screen.queryByRole("button", { name: "Confirm reset tree" })).toBeNull();
    });
    expect(screen.getByRole("button", { name: "Reset Tree" })).toBeInstanceOf(HTMLButtonElement);
  });
});
