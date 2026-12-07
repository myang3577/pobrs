// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// Test bodies read as one sequence of user steps.

import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { DUAL_POWER_SELECTION } from "./NodePowerControl";
import type { Game } from "../../backend/types";
import type { NodePowerState } from "./NodePowerControl";
import { TreeToolbar } from "./TreeToolbar";
import { createElement } from "react";

function noop(): void {
  // The tests do not use the handlers.
}

function renderToolbar(game?: Game, power?: NodePowerState): void {
  render(
    createElement(TreeToolbar, {
      allocated: [],
      game,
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
      power,
      query: "",
    }),
  );
}

describe("tree legend", () => {
  it("lists the path colors and node shapes", () => {
    renderToolbar();
    const legend = screen.getByRole("list", { name: "Tree legend" });
    const items = within(legend).getAllByRole("listitem");

    expect(items.map((item) => item.textContent)).toStrictEqual([
      "Main allocated",
      "Weapon set 1",
      "Weapon set 2",
      "Path preview",
      "Keystone",
      "Notable",
      "Mastery",
      "Jewel socket",
      "Anointed",
      "Timeless jewel change",
    ]);
    const colors = [...legend.querySelectorAll<HTMLElement>(".legend-swatch")].map(
      (swatch) => swatch.dataset["color"],
    );
    expect(colors).toStrictEqual(["#e8b84a", "#e86a4a", "#4ad69d", "#4fd8eb"]);
  });

  it("names the item-allocated halo by game in its own color", () => {
    renderToolbar("poe2");
    const legend = screen.getByRole("list", { name: "Tree legend" });
    const instilled = within(legend).getByText("Instilled");
    expect(instilled.querySelector("circle")?.getAttribute("stroke")).toBe("#2ec4b6");
    expect(within(legend).queryByText("Anointed")).toBeNull();
  });

  it("toggles with the Legend button", () => {
    renderToolbar();
    const toggle = screen.getByRole("button", { name: "Legend" });
    expect(toggle.getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(toggle);
    expect(screen.queryByRole("list", { name: "Tree legend" })).toBeNull();
    expect(toggle.getAttribute("aria-pressed")).toBe("false");

    fireEvent.click(toggle);
    expect(screen.getByRole("list", { name: "Tree legend" })).toBeInstanceOf(HTMLElement);
  });

  it("shows Offence (red) and Defence (blue) swatches when dual node power is active", () => {
    renderToolbar("poe1", {
      error: "",
      loading: false,
      mode: "total",
      onMode: noop,
      onReport: noop,
      onStat: noop,
      reportOpen: false,
      stat: DUAL_POWER_SELECTION,
    });
    const legend = screen.getByRole("list", { name: "Tree legend" });
    const labels = within(legend)
      .getAllByRole("listitem")
      .map((item) => item.textContent);
    expect(labels).toContain("Offence (red)");
    expect(labels).toContain("Defence (blue)");
    expect(labels).toContain("Offence + Defence");
  });
});
