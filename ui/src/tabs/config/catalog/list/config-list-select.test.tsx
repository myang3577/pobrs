// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Choices mirror the JSON of the backend, which has null for no boss damage type.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { ConfigChoice } from "../../../../backend/types/config";
import { ConfigListSelect } from "./ConfigListSelect";
import { createElement } from "react";

const CHOICES: readonly ConfigChoice[] = ["Average", "Physical", "Spell"].map((value) => ({
  boss_damage_type: null,
  label: value,
  tooltip: `${value} help`,
  value,
}));

interface Handlers {
  readonly onSelect: (choice: ConfigChoice) => void;
  readonly onPoint: ((choice: ConfigChoice | undefined) => void) | undefined;
}

function renderList(handlers: Handlers): HTMLElement {
  render(
    createElement(
      "div",
      null,
      createElement("span", { id: "damage" }, "Enemy Damage Type:"),
      createElement(ConfigListSelect, {
        choices: CHOICES,
        disabled: false,
        labelId: "damage",
        selected: 0,
        ...handlers,
      }),
    ),
  );
  return screen.getByRole("combobox", { name: "Enemy Damage Type:" });
}

describe(ConfigListSelect, () => {
  it("selects an entry with the arrow keys and Enter, and reports the pointed entry", () => {
    const onSelect = vi.fn<Handlers["onSelect"]>();
    const onPoint = vi.fn<NonNullable<Handlers["onPoint"]>>();
    const button = renderList({ onPoint, onSelect });
    expect(button.textContent).toBe("Average");

    fireEvent.keyDown(button, { key: "ArrowDown" });
    fireEvent.keyDown(button, { key: "ArrowDown" });
    expect(button.getAttribute("aria-expanded")).toBe("true");
    fireEvent.keyDown(button, { key: "Enter" });

    expect(onPoint.mock.calls).toStrictEqual([[CHOICES[0]], [CHOICES[1]], [undefined]]);
    expect(onSelect.mock.calls).toStrictEqual([[CHOICES[1]]]);
    expect(screen.queryByRole("listbox")).toBeNull();
  });

  it("closes on Escape and on a pick of the selected entry without a change", () => {
    const onSelect = vi.fn<Handlers["onSelect"]>();
    const button = renderList({ onPoint: undefined, onSelect });
    fireEvent.click(button);
    fireEvent.keyDown(button, { key: "Escape" });
    expect(screen.queryByRole("listbox")).toBeNull();

    fireEvent.click(button);
    fireEvent.click(screen.getByRole("option", { name: "Average" }));
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(onSelect).not.toHaveBeenCalled();
  });

  it("shows the help of the entries as titles without a row tooltip", () => {
    const button = renderList({ onPoint: undefined, onSelect: vi.fn<Handlers["onSelect"]>() });
    fireEvent.click(button);
    expect(screen.getByRole("option", { name: "Spell" }).title).toBe("Spell help");
  });
});
