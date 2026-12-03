// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// Test bodies read as one sequence of user steps.

import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { TreeToolbar } from "./TreeToolbar";
import { createElement } from "react";

function noop(): void {
  // The tests do not use the handlers.
}

function renderToolbar(): void {
  render(
    createElement(TreeToolbar, {
      allocated: [],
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
    ]);
    const colors = [...legend.querySelectorAll<HTMLElement>(".legend-swatch")].map(
      (swatch) => swatch.dataset["color"],
    );
    expect(colors).toStrictEqual(["#e8b84a", "#e86a4a", "#4ad69d", "#4fd8eb"]);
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
});
