// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentBuild, importBuild, loadData, openTab, renderApp } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import {
  dragSet,
  manageTrees,
  selectTreeSpec,
  treeOptions,
  treeSets,
} from "../../tabs/sets/set-test-support";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

type SetTab = "Tree" | "Items" | "Skills" | "Config";

const NAMES = {
  Config: {
    bar: "Config set:",
    list: "Config Sets",
    manager: "Manage Config Sets",
    tab: "Configuration",
  },
  Items: { bar: "Item set:", list: "Item Sets", manager: "Manage Item Sets", tab: "Items" },
  Skills: { bar: "Skill set:", list: "Skill Sets", manager: "Manage Skill Sets", tab: "Skills" },
  Tree: { bar: "Tree Spec", list: "Passive Trees", manager: "Manage Passive Trees", tab: "Tree" },
} as const;

const ACTIVE_FIELDS = {
  Config: "active_config_set",
  Items: "active_item_set",
  Skills: "active_skill_set",
  Tree: "active_spec",
} as const;

const SET_TABS: readonly SetTab[] = ["Tree", "Items", "Skills", "Config"];

/** Tabs whose set selector is a drop-down that shows a tooltip for each set. */
const DROPDOWN_TABS: ReadonlySet<SetTab> = new Set(["Tree", "Items"]);

/** The tabs whose set drop-down upstream disables while the build has one set. */
const LOCKED_WITH_ONE_SET: ReadonlySet<SetTab> = new Set(["Skills", "Config", "Items"]);

async function openWithBuild(tab: SetTab): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab(NAMES[tab].tab);
  return client;
}

function select(tab: SetTab): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>(NAMES[tab].bar);
}

function manager(tab: SetTab): HTMLElement {
  return screen.getByRole("dialog", { name: NAMES[tab].manager });
}

function rows(tab: SetTab): readonly HTMLElement[] {
  const list = within(manager(tab)).getByRole("listbox", { name: NAMES[tab].list });
  return within(list).getAllByRole("option");
}

function openManager(tab: SetTab): void {
  if (tab === "Tree") {
    manageTrees();
  } else {
    const bar = screen.getByText(NAMES[tab].bar, { selector: "span" }).parentElement;
    if (bar === null) {
      throw new Error(`Missing ${tab} set selector`);
    }
    fireEvent.click(within(bar).getByRole("button", { name: "Manage..." }));
  }
}

function closeManager(tab: SetTab): void {
  fireEvent.click(within(manager(tab)).getByRole("button", { name: "Done" }));
}

function chooseRow(tab: SetTab, position: number): HTMLElement {
  const row = rows(tab)[position];
  if (row === undefined) {
    throw new Error(`Missing set at ${position}`);
  }
  return row;
}

function optionTexts(tab: SetTab): readonly (string | null)[] {
  if (!DROPDOWN_TABS.has(tab)) {
    return [...select(tab).options].map((option) => option.text);
  }
  const combo = treeSets(NAMES[tab].bar);
  fireEvent.click(combo);
  const names = within(treeOptions(NAMES[tab].bar))
    .getAllByRole("option")
    .map((option) => option.textContent)
    .filter((name) => name !== "Manage trees... (ctrl-m)");
  fireEvent.keyDown(combo, { key: "Escape" });
  return names;
}

function selectSet(tab: SetTab, position: "first" | "second"): void {
  if (DROPDOWN_TABS.has(tab)) {
    selectTreeSpec(position, NAMES[tab].bar);
  } else {
    const values = { first: "1", second: "2" };
    fireEvent.change(select(tab), { target: { value: values[position] } });
  }
}

function deleteButton(tab: SetTab): HTMLButtonElement | undefined {
  return within(manager(tab)).getAllByRole<HTMLButtonElement>("button", { name: "Delete" }).at(0);
}

async function deleteLastAndExpect(tab: SetTab, expectedCount: number): Promise<void> {
  const last = chooseRow(tab, expectedCount);
  fireEvent.click(last);
  fireEvent.keyDown(last, { key: "Delete" });
  fireEvent.click(
    within(screen.getByRole("dialog", { name: /^Delete /u })).getByRole("button", {
      name: "Delete",
    }),
  );
  await vi.waitFor(() => {
    expect(rows(tab)).toHaveLength(expectedCount);
  });
}

function fillPrompt(title: string): void {
  const popup = screen.getByRole("dialog");
  fireEvent.change(within(popup).getByRole("textbox"), { target: { value: title } });
  fireEvent.click(within(popup).getByRole("button", { name: "Save" }));
}

async function createThirdSet(tab: SetTab): Promise<IpcClient> {
  const client = await openWithBuild(tab);
  openManager(tab);
  fireEvent.click(within(manager(tab)).getByRole("button", { name: "New" }));
  fillPrompt("Third set");
  await vi.waitFor(() => {
    expect(rows(tab)).toHaveLength(3);
  });
  fireEvent.doubleClick(chooseRow(tab, 2));
  await vi.waitFor(async () => {
    const build = await currentBuild(client);
    expect(build[ACTIVE_FIELDS[tab]]).toBe(3);
  });
  return client;
}

describe("set selectors", () => {
  it.each(SET_TABS)("switches the %s set and undoes it", async (tab) => {
    const field = ACTIVE_FIELDS[tab];
    const client = await openWithBuild(tab);
    expect(optionTexts(tab)).toStrictEqual(["Default", expect.stringMatching(/^(?:Tree|Set) 2$/u)]);
    await expect(currentBuild(client)).resolves.toMatchObject({ [field]: 1 });

    selectSet(tab, "second");
    await vi.waitFor(async () => {
      await expect(currentBuild(client)).resolves.toMatchObject({ can_undo: true, [field]: 2 });
    });
    await client.undoBuild();
    await expect(currentBuild(client)).resolves.toMatchObject({ [field]: 1 });
  });

  it.each(SET_TABS)(
    "creates, copies, renames, deletes, guards last set, and undoes on %s",
    async (tab) => {
      await createThirdSet(tab);

      fireEvent.click(chooseRow(tab, 2));
      fireEvent.click(within(manager(tab)).getByRole("button", { name: "Copy" }));
      expect(within(screen.getByRole("dialog")).getByRole<HTMLInputElement>("textbox").value).toBe(
        "Third set",
      );
      fillPrompt("Fourth set");
      await vi.waitFor(() => {
        expect(chooseRow(tab, 3).textContent).toContain("Fourth set");
      });
      fireEvent.click(chooseRow(tab, 3));
      fireEvent.keyDown(chooseRow(tab, 3), { key: "F2" });
      fillPrompt("Endgame");
      await vi.waitFor(() => {
        expect(chooseRow(tab, 3).textContent).toContain("Endgame");
      });
      fireEvent.click(chooseRow(tab, 3));
      expect(deleteButton(tab)?.disabled).toBe(false);

      await deleteLastAndExpect(tab, 3);
      await deleteLastAndExpect(tab, 2);
      await deleteLastAndExpect(tab, 1);
      fireEvent.click(chooseRow(tab, 0));
      expect(deleteButton(tab)?.disabled).toBe(true);

      closeManager(tab);
      expect(select(tab).disabled).toBe(LOCKED_WITH_ONE_SET.has(tab));
      fireEvent.click(screen.getByRole("button", { name: "Undo" }));
      await vi.waitFor(() => {
        expect(optionTexts(tab)).toHaveLength(2);
      });
      openManager(tab);
      fireEvent.click(chooseRow(tab, 1));
      expect(deleteButton(tab)?.disabled).toBe(false);
    },
  );

  it("cancels the delete of a tree spec", async () => {
    await openWithBuild("Tree");
    openManager("Tree");
    fireEvent.click(chooseRow("Tree", 1));
    fireEvent.keyDown(chooseRow("Tree", 1), { key: "Delete" });
    const confirm = screen.getByRole("dialog", { name: "Delete Tree" });
    fireEvent.click(within(confirm).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog", { name: "Delete Tree" })).toBeNull();
    expect(rows("Tree")).toHaveLength(2);
  });

  it("moves the active tree spec and keeps its nodes", async () => {
    const client = await createThirdSet("Tree");
    const before = await currentBuild(client);
    dragSet(chooseRow("Tree", 2), chooseRow("Tree", 1));
    await vi.waitFor(() => {
      expect(chooseRow("Tree", 1).textContent).toMatch(/Third set .*\(Current\)$/u);
    });
    closeManager("Tree");
    expect(optionTexts("Tree")).toStrictEqual(["Default", "Third set", "Tree 2"]);
    const after = await currentBuild(client);
    expect(after.allocated_nodes).toStrictEqual(before.allocated_nodes);
    selectTreeSpec("first");
    await vi.waitFor(async () => {
      const first = await currentBuild(client);
      expect(first.allocated_nodes).toStrictEqual([1, 2, 3, 4]);
    });
  });

  it("switches the weapon set of the active item set", async () => {
    const client = await openWithBuild("Items");
    const set1 = screen.getByRole("button", { name: "Weapon Set I" });
    const set2 = screen.getByRole("button", { name: "Weapon Set II" });
    expect(set1.getAttribute("aria-pressed")).toBe("true");
    expect(set2.getAttribute("aria-pressed")).toBe("false");
    expect(screen.getByRole("combobox", { name: "Item in Weapon 1" })).toBeDefined();

    fireEvent.click(set2);
    await vi.waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Weapon Set II" }).getAttribute("aria-pressed"),
      ).toBe("true");
    });
    expect(screen.queryByRole("combobox", { name: "Item in Weapon 1" })).toBeNull();
    await expect(currentBuild(client)).resolves.toMatchObject({ weapon_set: 2 });

    fireEvent.click(screen.getByRole("button", { name: "Weapon Set I" }));
    await vi.waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Weapon Set I" }).getAttribute("aria-pressed"),
      ).toBe("true");
    });
  });

  it.each(SET_TABS)(
    "activates the previous middle set when deleting the active third %s set",
    async (tab) => {
      const client = await createThirdSet(tab);
      await deleteLastAndExpect(tab, 2);
      expect(chooseRow(tab, 1).textContent).toContain("(Current)");
      await expect(currentBuild(client)).resolves.toMatchObject({ [ACTIVE_FIELDS[tab]]: 2 });
    },
  );

  it("rejects an unknown set in the mock backend", async () => {
    const client = await openWithBuild("Items");
    await expect(client.setActiveItemSet(9)).rejects.toThrow("item set 9 not found");
    await expect(client.setActiveSpec(0)).rejects.toThrow("tree spec 0 not found");
  });
});
