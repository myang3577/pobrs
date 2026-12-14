// Node IDs and counts read clearer as literals.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it } from "vitest";
import type { AllocationCounts } from "../../../backend/types";
import { PointSummary } from "./PointSummary";
import { createElement } from "react";
import { render } from "@testing-library/react";

/** Renders the points of the top bar. */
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

  it("hides the ascendancy count when it is zero", () => {
    renderSummary({ budget_points: 12 });
    expect(summaryTexts()).toStrictEqual(["Allocated: 12"]);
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
});
