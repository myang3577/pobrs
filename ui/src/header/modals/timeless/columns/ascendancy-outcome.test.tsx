// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

// DOM nodes are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { change, desired, finderActions, openFinderWith } from "../finder-test-support";
import { describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

describe("required ascendancy outcome", () => {
  it("adds the required outcome of Reclaimed Malevolence to the desired list", async () => {
    openFinderWith(await finderActions());
    await screen.findByRole("option", { name: "Lethal Pride" });
    expect(screen.queryByLabelText("Required ascendancy outcome:")).toBeNull();
    change("Jewel Type:", "11");
    const outcome = await screen.findByLabelText<HTMLSelectElement>("Required ascendancy outcome:");
    expect([...outcome.options].map((option) => option.text)).toStrictEqual([
      "Any",
      "Profane Bloom",
      "Unholy Might",
    ]);
    const nodes = within(screen.getByLabelText("Search for Node:"))
      .getAllByRole("option")
      .map((option) => option.textContent);
    expect(nodes).toStrictEqual(["...", "Blasphemy"]);

    fireEvent.change(desired(), { target: { value: "abyss_special_notable_1, 1, 0, 0" } });
    fireEvent.change(outcome, { target: { value: "abyss_special_ascendancy_notable_2" } });
    expect(desired().value).toBe(
      "abyss_special_notable_1, 1, 0, 0\nabyss_special_ascendancy_notable_2, 1, 0, 1",
    );
    expect(outcome.value).toBe("abyss_special_ascendancy_notable_2");
    fireEvent.change(outcome, { target: { value: "" } });
    expect(desired().value).toBe("abyss_special_notable_1, 1, 0, 0");
  });
});
