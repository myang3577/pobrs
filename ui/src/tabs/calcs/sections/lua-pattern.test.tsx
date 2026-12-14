// Test steps read clearer inline.
/* oxlint-disable eslint/max-statements */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { CalcsSearch } from "./CalcsSearch";
import { luaPatternMatch } from "./lua-pattern";

describe(luaPatternMatch, () => {
  it("matches case-insensitively with Lua character classes and quantifiers", () => {
    expect([
      luaPatternMatch("Skill Hit Damage", "hit.*damage"),
      luaPatternMatch("Total DPS", "^total"),
      luaPatternMatch("Total DPS", "dps$"),
      luaPatternMatch("Stage 3 Bonus", "%d+"),
      luaPatternMatch("Armour", "%d+"),
      luaPatternMatch("Cold Resist", "%a+%s+resist"),
      luaPatternMatch("Fire-Res", "fire%-res"),
      luaPatternMatch("abc123", "a.-3"),
    ]).toStrictEqual([true, true, true, true, false, true, true, true]);
  });

  it("handles character sets, negated sets, and invalid patterns safely", () => {
    expect([
      luaPatternMatch("Cold", "[cf]old"),
      luaPatternMatch("Gold", "[cf]old"),
      luaPatternMatch("Cold", "[^f]old"),
      luaPatternMatch("Fire (10%)", "%(10%%%)"),
      luaPatternMatch("Armour", "[unclosed"),
      luaPatternMatch("Armour", ""),
    ]).toStrictEqual([true, false, true, true, false, false]);
  });
});

function searchBox(): HTMLElement {
  const parent = screen.getByLabelText("Search").parentElement;
  if (parent === null) {
    throw new Error("missing search wrapper");
  }
  return parent;
}

describe(CalcsSearch, () => {
  it("focuses the Search input on Ctrl+F and Cmd+F", () => {
    const onChange = vi.fn<(value: string) => void>();
    render(<CalcsSearch value="" onChange={onChange} />);
    const input = screen.getByLabelText<HTMLInputElement>("Search");

    expect(document.activeElement).not.toBe(input);
    fireEvent.keyDown(document, { ctrlKey: true, key: "f" });
    expect(document.activeElement).toBe(input);

    input.blur();
    fireEvent.keyDown(document, { key: "F", metaKey: true });
    expect(document.activeElement).toBe(input);
  });

  it("shows the x clear button only on hover when non-empty and clears on click", () => {
    const onChange = vi.fn<(value: string) => void>();
    const { rerender } = render(<CalcsSearch value="" onChange={onChange} />);
    const wrapper = searchBox();

    fireEvent.mouseEnter(wrapper);
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();

    rerender(<CalcsSearch value="armour" onChange={onChange} />);
    const clear = screen.getByRole("button", { name: "Clear search" });
    expect(clear.textContent).toBe("x");
    fireEvent.click(clear);
    expect(onChange).toHaveBeenCalledWith("");

    fireEvent.mouseLeave(wrapper);
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
  });
});
