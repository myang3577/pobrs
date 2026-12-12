// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { compareWithChanged } from "../test-helpers";
import { renderLoadedPoe1 } from "../../../testing/test-support";

const ADDED = { groupIndex: 0, level: 18, nameSpec: "Added Fire Damage", quality: 5 };

function openSkills(): void {
  const views = screen.getByRole("tablist", { name: "Compare views" });
  fireEvent.click(within(views).getByRole("tab", { name: "Skills" }));
}

function firstListText(name: RegExp): string {
  const [list] = screen.getAllByRole("list", { name });
  return list?.textContent ?? "";
}

describe("skills view of the compare tab", () => {
  it("shows the groups of both builds side by side with the gem differences", async () => {
    const client = await renderLoadedPoe1();
    await compareWithChanged(client, async (changed) => changed.addGem(ADDED));
    openSkills();
    expect(firstListText(/^Primary gems of /u)).toContain("- Added Fire Damage");
    expect(firstListText(/^Compared gems of /u)).toContain("+ Added Fire Damage 18/5");
  });
});
