// Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { PointSummary, WeaponSetPoints } from "./PointSummary";
import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { AllocationCounts } from "../../../backend/types";
import { TreeToolbar } from "../TreeToolbar";
import type { TreeToolbarProps } from "../TreeToolbar";
import { createElement } from "react";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { selectTreeSpec } from "../../../tabs/sets/set-test-support";

function noop(): void {
  // The tests do not use the handlers.
}

/** Renders the points of the top bar and the weapon set points of the tree bar. */
function renderSummary(counts: Partial<AllocationCounts>): void {
  const all: AllocationCounts = {
    ascendancy: 0,
    budget_points: 0,
    gold_per_point: 0,
    max_ascendancy: 0,
    max_points: 0,
    points: 0,
    progress: {
      act: 1,
      extra_points: 0,
      labyrinth: null,
      quest_points: 0,
      required_level: 1,
    },
    total: 0,
    ...counts,
  };
  render(createElement(PointSummary, { counts: all }));
  if (all.weapon_sets !== undefined) {
    render(createElement(WeaponSetPoints, { sets: all.weapon_sets }));
  }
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
    renderSummary({ ascendancy: 6, budget_points: 98 });
    expect(summaryTexts()).toStrictEqual(["Allocated: 98", "Asc: 6"]);
  });

  it("hides the ascendancy and weapon set counts when they are zero", () => {
    renderSummary({ budget_points: 12, weapon_sets: { count: 2, max: 24, used: [0, 0, 0] } });
    expect(summaryTexts()).toStrictEqual(["Allocated: 12"]);
    expect(screen.queryByText(/Weapon Set/u)).toBeNull();
  });

  it("shows only the weapon set that has nodes", () => {
    renderSummary({ budget_points: 5, weapon_sets: { count: 2, max: 24, used: [0, 1, 0] } });
    expect(summaryTexts()).toStrictEqual(["Allocated: 5", "Weapon Set 2: 1 / 24"]);
  });
});

describe("tree point budgets", () => {
  it("shows the PoE 1 passive and ascendancy budgets within the limits", () => {
    renderSummary({ ascendancy: 8, budget_points: 115, max_ascendancy: 8, max_points: 123 });
    expect(summaryTexts()).toStrictEqual(["Allocated: 115 / 123", "Asc: 8 / 8"]);
    expect(overTexts()).toStrictEqual([]);
  });

  it("marks the passive and ascendancy counts over their budgets in red", () => {
    renderSummary({ ascendancy: 10, budget_points: 125, max_ascendancy: 8, max_points: 123 });
    expect(overTexts()).toStrictEqual(["Allocated: 125 / 123", "Asc: 10 / 8"]);
  });

  it("shows the PoE 2 weapon set budgets and marks a set over its budget", () => {
    renderSummary({
      budget_points: 100,
      max_points: 123,
      points: 103,
      weapon_sets: { count: 3, max: 24, used: [25, 3, 2] },
    });
    expect(summaryTexts()).toStrictEqual([
      "Allocated: 100 / 123",
      "Weapon Set 1: 25 / 24",
      "Weapon Set 2: 3 / 24",
      "Weapon Set 3: 2 / 24",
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

    selectTreeSpec("second");
    await vi.waitFor(() => {
      expect(screen.queryByRole("button", { name: "Confirm reset tree" })).toBeNull();
    });
    expect(screen.getByRole("button", { name: "Reset Tree" })).toBeInstanceOf(HTMLButtonElement);
  });
});
