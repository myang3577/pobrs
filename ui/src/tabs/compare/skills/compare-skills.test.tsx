// Test bodies read as one sequence of user steps. Indexes read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { compareWithChanged } from "../test-helpers";
import { renderLoadedPoe1 } from "../../../testing/test-support";

const ADDED = { groupIndex: 0, level: 18, nameSpec: "Added Fire Damage", quality: 5 };

function openSkills(): void {
  const views = screen.getByRole("tablist", { name: "Compare views" });
  fireEvent.click(within(views).getByRole("tab", { name: "Skills" }));
}

function firstList(name: RegExp): HTMLElement {
  const [list] = screen.getAllByRole("list", { name });
  if (list === undefined) {
    throw new Error(`no list ${name.source}`);
  }
  return list;
}

/** The texts of the highlighted gems of `list`. */
function highlighted(list: HTMLElement): (string | null)[] {
  return within(list)
    .getAllByRole("listitem")
    .filter((item) => item.dataset["highlighted"] === "true")
    .map((item) => item.textContent);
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

  it("highlights the gems that a hovered support supports, in its own group", async () => {
    const client = await renderLoadedPoe1();
    // The demo build has its support disabled. The compared build enables it.
    await compareWithChanged(client, async (changed) => changed.toggleGem(0, 1));
    openSkills();
    const list = firstList(/^Compared gems of /u);
    const support = within(list).getByRole("button", { name: "Melee Physical Damage" });
    fireEvent.mouseEnter(support);
    await vi.waitFor(() => {
      expect(support.closest("li")?.dataset["highlighted"]).toBe("true");
    });
    expect(highlighted(list)).toStrictEqual(["Cleave 20/20", "Melee Physical Damage 20/0"]);
    expect(highlighted(firstList(/^Primary gems of /u))).toStrictEqual([]);
    fireEvent.mouseLeave(support);
    expect(support.closest("li")?.dataset["highlighted"]).toBe("false");
  });
});
