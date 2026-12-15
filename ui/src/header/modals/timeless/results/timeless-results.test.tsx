// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, vitest/max-expects */
/* oxlint-disable vitest/no-conditional-in-test */

import {
  button,
  desired,
  finderActions,
  openFinderWith,
  startSearch,
} from "../finder-test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { TimelessFinderActions } from "../TimelessFinderButton";

const SUMMARY = "Scanned 4 seeds · 2 matches (showing top 2)";
const APPLIED = undefined;
const DIALOG = "Find a Timeless Jewel";

describe("the results of Find a Timeless Jewel", () => {
  it("lists the seeds, adds one on a double click, and stays open", async () => {
    const onApply = vi
      .fn<TimelessFinderActions["onApply"]>()
      .mockResolvedValueOnce("Cannot apply this seed.")
      .mockResolvedValueOnce(APPLIED);
    openFinderWith({ ...(await finderActions()), onApply });
    await startSearch();

    await screen.findByText(SUMMARY);
    const results = screen.getByRole("listbox", { name: "Search results" });
    const rows = within(results).getAllByRole("option");
    expect(rows.map((row) => row.textContent)).toStrictEqual(["10500:  1", "12000:  1"]);
    const [top] = rows;
    if (top === undefined) {
      throw new Error("no row");
    }
    expect(top.title).toBe(
      [
        "Double click to add this jewel to your build.",
        "Node List:",
        "        5% chance to deal Double Damage:",
        "                notable 4",
        "Combined Node Weight: 1",
      ].join("\n"),
    );

    fireEvent.click(screen.getByRole("checkbox", { name: "Socket Jewel:" }));
    expect(top.title).toContain("That jewel socket is not allocated");
    fireEvent.doubleClick(top);
    const error = await screen.findByRole("alert");
    expect(error.textContent).toBe("Cannot apply this seed.");
    expect(onApply).toHaveBeenLastCalledWith({
      conqueror: "Kaom",
      devotion_variants: [1, 1],
      jewel_type: 2,
      seed: 10_500,
      socket_jewel: true,
      socket_node_id: 8,
    });
    fireEvent.doubleClick(top);
    await vi.waitFor(() => {
      expect(top.className).toBe("muted");
    });
    expect(top.title).toContain("Lethal Pride 10500 was successfully added to your build.");
    fireEvent.doubleClick(top);
    expect(onApply).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("dialog", { name: DIALOG })).toBeInstanceOf(HTMLElement);
  });

  it("empties the lists and the results on Reset and closes on Cancel", async () => {
    const actions = await finderActions();
    openFinderWith(actions);
    await startSearch();
    await screen.findByText(SUMMARY);
    fireEvent.click(button("Reset"));
    expect(desired().value).toBe("");
    expect(screen.queryByText(SUMMARY)).toBeNull();
    expect(actions.onSave).toHaveBeenLastCalledWith(
      expect.objectContaining({ search_list: "", search_list_fallback: "" }),
    );
    fireEvent.click(button("Cancel"));
    expect(screen.queryByRole("dialog", { name: DIALOG })).toBeNull();
  });
});
