// Scroll positions and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { GemOption } from "../../../../backend/types";
import { GemSelectDropdown } from "./GemSelectDropdown";
import type { JSX } from "react";

/** Forty supports, `Support 00` to `Support 39`. */
const GEMS: readonly GemOption[] = Array.from({ length: 40 }, (_gem, index) => {
  const name = `Support ${String(index).padStart(2, "0")}`;
  return {
    can_imbue: false,
    color: "int",
    default_level: 20,
    gem_id: `Gems/${name}`,
    is_exceptional: false,
    is_support: true,
    level_requirement: 1,
    listing: "listed",
    name,
    skill_id: name,
    tags: ["support"],
  };
});

function dropdown(query: string): JSX.Element {
  return (
    <GemSelectDropdown
      id="gems"
      label="Gems"
      list={GEMS}
      query={query}
      sort={{ byDps: false, entries: new Map() }}
      selected={-1}
      onHover={vi.fn<(index: number) => void>()}
      onLeave={vi.fn<() => void>()}
      onPick={vi.fn<(gem: GemOption) => void>()}
      onKeyDown={vi.fn<() => void>()}
    >
      {undefined}
    </GemSelectDropdown>
  );
}

function shownNames(): string[] {
  return screen.getAllByRole("option").map((row) => row.textContent);
}

describe("gem combobox list", () => {
  it("scrolls back to the top on a new search", () => {
    const { rerender } = render(dropdown("s"));
    const list = screen.getByRole("listbox");
    list.scrollTop = 20 * 18;
    fireEvent.scroll(list);
    expect(shownNames()).not.toContain("Support 00");

    rerender(dropdown("su"));
    expect(list.scrollTop).toBe(0);
    expect(shownNames()[0]).toBe("Support 00");
  });
});
