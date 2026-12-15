import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { TreeToolbar } from "./TreeToolbar";
import { createElement } from "react";

function noop(): void {
  // The tests do not use the handler.
}

function renderToolbar(search: { readonly onNext: () => void; readonly onPrev: () => void }): void {
  render(
    createElement(TreeToolbar, {
      controls: {
        convert: createElement("p", {}, "This is an older tree version"),
        finder: createElement("button", { type: "button" }, "Find Timeless Jewel"),
        specs: createElement("button", { type: "button" }, "Reset Tree/Tattoos"),
      },
      onQuery: noop,
      query: "life",
      ...search,
    }),
  );
}

describe(TreeToolbar, () => {
  it("puts the controls in the order of the upstream bar", () => {
    renderToolbar({ onNext: noop, onPrev: noop });
    const search = screen.getByRole("searchbox", { name: "Search nodes" });
    expect(search.getAttribute("placeholder")).toBe("Search");
    const controls = [...document.querySelectorAll(".tree-toolbar button, .tree-toolbar input")];
    expect(controls).toStrictEqual([
      screen.getByRole("button", { name: "Reset Tree/Tattoos" }),
      search,
      screen.getByRole("button", { name: "Find Timeless Jewel" }),
    ]);
  });

  it("puts the convert bar of an older tree above the bar", () => {
    renderToolbar({ onNext: noop, onPrev: noop });
    const convert = screen.getByText("This is an older tree version");
    expect(convert.nextElementSibling?.className).toBe("tree-toolbar");
  });

  it("selects the next match with Enter and the previous one with Shift+Enter", () => {
    const log: string[] = [];
    renderToolbar({
      onNext: vi.fn<() => void>(() => {
        log.push("next");
      }),
      onPrev: vi.fn<() => void>(() => {
        log.push("prev");
      }),
    });
    const input = screen.getByRole("searchbox", { name: "Search nodes" });
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.keyDown(input, { key: "Enter", shiftKey: true });
    fireEvent.keyDown(input, { key: "a" });
    expect(log).toStrictEqual(["next", "prev"]);
  });
});
