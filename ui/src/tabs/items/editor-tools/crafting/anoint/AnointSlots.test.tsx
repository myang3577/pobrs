// Null clears an anoint, and slot numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { AnointPicker } from "./AnointPicker";

const ANOINTS = ["Beef", "Charisma"];
const NOTABLES = [{ id: 1, name: "Heavy Buffer", stats: [] }];

describe("several anoints of one item", () => {
  it("sets and clears each anoint, and offers the next one", async () => {
    const onChange = vi
      .fn<(slot: number, notable: string | null) => Promise<boolean>>()
      .mockResolvedValue(true);
    render(
      <AnointPicker
        game="poe1"
        anoints={ANOINTS}
        slotCount={4}
        notables={NOTABLES}
        disabled={false}
        onChange={onChange}
      />,
    );
    expect(
      screen.getAllByText(/^Anoint \d$/u).map((label) => label.parentElement?.textContent),
    ).toStrictEqual(["Anoint 1BeefSetClear", "Anoint 2CharismaSetClear", "Anoint 3NoneSet"]);

    fireEvent.click(screen.getByRole("button", { name: "Clear anoint 2" }));
    fireEvent.click(screen.getByRole("button", { name: "Set anoint 3" }));
    fireEvent.change(screen.getByLabelText("Search anoint notable"), {
      target: { value: "heavy" },
    });
    fireEvent.click(await screen.findByRole("button", { name: /Heavy Buffer/u }));
    expect(onChange.mock.calls).toStrictEqual([
      [1, null],
      [2, "Heavy Buffer"],
    ]);
  });
});
