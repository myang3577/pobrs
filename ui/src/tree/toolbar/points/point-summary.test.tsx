// Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { AllocMode, AllocationCounts, Game } from "../../../backend/types";
import {
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
  renderLoadedPoe1,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { PointSummary } from "./PointSummary";
import { TreeToolbar } from "../TreeToolbar";
import type { TreeToolbarProps } from "../TreeToolbar";
import { createElement } from "react";
import { installFakeCanvas } from "../../../testing/fake-canvas";
import { selectTreeSpec } from "../../../tabs/sets/set-test-support";

function noop(): void {
  // The tests do not use the handlers.
}

/** Renders the top-bar point summary. */
function renderSummary(
  counts: Partial<AllocationCounts>,
  options?: {
    readonly game?: Game;
    readonly allocMode?: AllocMode;
    readonly onCycleAllocMode?: () => void;
  },
): void {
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
  render(
    createElement(PointSummary, {
      allocMode: options?.allocMode,
      counts: all,
      game: options?.game,
      onCycleAllocMode: options?.onCycleAllocMode,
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

function summaryParts(): string[] {
  return [...document.querySelectorAll(".point-summary-part")].map(
    (entry) => entry.textContent ?? "",
  );
}

function overTexts(): string[] {
  return [...document.querySelectorAll(".point-summary-over")].map(
    (entry) => entry.textContent ?? "",
  );
}

function pressedAllocMode(): string {
  const pressed = within(screen.getByRole("group", { name: "Passive allocation mode" }))
    .getAllByRole("button")
    .find((button) => button.getAttribute("aria-pressed") === "true");
  return pressed?.textContent ?? "";
}

function cyclePointDisplay(steps: number): string[] {
  const pointButton = within(screen.getByRole("banner")).getByRole("button", {
    name: /Passive points/u,
  });
  const seen = [pressedAllocMode()];
  for (let step = 0; step < steps; step += 1) {
    fireEvent.click(pointButton);
    seen.push(pressedAllocMode());
  }
  return seen;
}

describe("tree point summary", () => {
  it("shows compact passive and ascendancy counts without prefixes, including 0 ascendancy", () => {
    renderSummary({ ascendancy: 0, budget_points: 12, max_ascendancy: 8, max_points: 123 });
    expect(summaryParts()).toStrictEqual(["12 / 123", "0 / 8"]);
    expect(screen.queryByText(/Allocated:/u)).toBeNull();
    expect(screen.queryByText(/Asc:/u)).toBeNull();
  });

  it("shows all active PoE 2 weapon sets (including 0 / max) inside the top-bar display", () => {
    renderSummary(
      {
        ascendancy: 0,
        budget_points: 5,
        max_ascendancy: 8,
        max_points: 123,
        weapon_sets: { count: 2, max: 24, used: [0, 1, 0] },
      },
      { game: "poe2" },
    );
    expect(summaryParts()).toStrictEqual(["5 / 123", "0 / 24", "1 / 24", "0 / 8"]);
  });

  it("cycles PoE 2 allocation mode when the top-bar point display is clicked", () => {
    const onCycleAllocMode = vi.fn<() => void>();
    renderSummary(
      {
        ascendancy: 2,
        budget_points: 10,
        max_ascendancy: 8,
        max_points: 123,
        weapon_sets: { count: 2, max: 24, used: [0, 0, 0] },
      },
      { allocMode: 0, game: "poe2", onCycleAllocMode },
    );
    fireEvent.click(screen.getByRole("button", { name: /Passive points/u }));
    expect(onCycleAllocMode).toHaveBeenCalledExactlyOnceWith();
  });

  it("syncs PoE 2 point display cycling with the Tree tab allocation mode toggle", async () => {
    installFakeCanvas();
    await renderApp();
    await loadData("PoE 2");
    await importBuild(POE2_XML);
    openTab("Tree");

    expect(cyclePointDisplay(3)).toStrictEqual(["Main", "Set 1", "Set 2", "Main"]);
  });
});

describe("tree point budgets", () => {
  it("shows the PoE 1 passive and ascendancy budgets within the limits", () => {
    renderSummary({ ascendancy: 8, budget_points: 115, max_ascendancy: 8, max_points: 123 });
    expect(summaryParts()).toStrictEqual(["115 / 123", "8 / 8"]);
    expect(overTexts()).toStrictEqual([]);
  });

  it("marks the passive and ascendancy counts over their budgets in red", () => {
    renderSummary({ ascendancy: 10, budget_points: 125, max_ascendancy: 8, max_points: 123 });
    expect(overTexts()).toStrictEqual(["125 / 123", "10 / 8"]);
  });

  it("shows the PoE 2 weapon set budgets and marks a set over its budget", () => {
    renderSummary(
      {
        ascendancy: 4,
        budget_points: 100,
        max_ascendancy: 8,
        max_points: 123,
        points: 103,
        weapon_sets: { count: 3, max: 24, used: [25, 3, 2] },
      },
      { game: "poe2" },
    );
    expect(summaryParts()).toStrictEqual(["100 / 123", "25 / 24", "3 / 24", "2 / 24", "4 / 8"]);
    expect(overTexts()).toStrictEqual(["25 / 24"]);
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
