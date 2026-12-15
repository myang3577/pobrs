// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  POE2_XML,
  chooseListEntry,
  currentBuild,
  importBuild,
  loadData,
  openConfigTab,
  renderApp,
} from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { ConfigNumberInput } from "./ConfigNumberInput";
import { CustomModifiers } from "./CustomModifiers";
import type { IpcClient } from "../../backend/types";
import { createElement } from "react";

const CUSTOM_MODS = "+100 to maximum Life\n50% increased Fire Damage";

async function openConfig(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  await openConfigTab();
  return client;
}

async function configValue(client: IpcClient, name: string): Promise<string | undefined> {
  const build = await currentBuild(client);
  return build.config.find((input) => input.name === name)?.value;
}

async function expectConfig(client: IpcClient, name: string, value: string): Promise<void> {
  await vi.waitFor(async () => {
    await expect(configValue(client, name)).resolves.toBe(value);
  });
}

/** The label of the selected entry of the list `label`. */
function shownEntry(label: string): string | null {
  return screen.getByRole("combobox", { name: label }).textContent;
}

/** The labels of the entries of the list `label`. It opens the list and closes it again. */
function entries(label: string): readonly (string | null)[] {
  const button = screen.getByRole("combobox", { name: label });
  fireEvent.click(button);
  const list = screen.getByRole("listbox", { name: label });
  const labels = within(list)
    .getAllByRole("option")
    .map((option) => option.textContent);
  fireEvent.click(button);
  return labels;
}

async function lifeOf(client: IpcClient): Promise<number | null | undefined> {
  const build = await currentBuild(client);
  return build.stats["Life"];
}

const BOSS_TIER = "Is the enemy a Boss?";

describe("config tab", () => {
  it("sets the boss tier", async () => {
    const client = await openConfig();

    expect(entries(BOSS_TIER)).toStrictEqual([
      "No",
      "Standard Boss",
      "Guardian/Pinnacle Boss",
      "Uber Pinnacle Boss",
    ]);
    chooseListEntry(BOSS_TIER, "Uber Pinnacle Boss");
    await expectConfig(client, "enemyIsBoss", "Uber");
    await vi.waitFor(() => {
      expect(shownEntry(BOSS_TIER)).toBe("Uber Pinnacle Boss");
    });
  });

  it("shows the sections of upstream and saves a checkbox", async () => {
    const client = await openConfig();
    const headings = [...document.querySelectorAll(".config-section summary")].map(
      (heading) => heading.textContent,
    );

    expect(headings).toStrictEqual(["General", "Skill Options", "When In Combat", "Enemy Stats"]);
    expect(screen.getByRole("region", { name: "Configuration" })).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByLabelText("Do you have Onslaught?"));
    await expectConfig(client, "buffOnslaught", "true");
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Do you have Onslaught?").checked).toBe(true);
    });
  });

  it("applies custom modifiers and recalculates stats", async () => {
    const client = await openConfig();
    const apply = screen.getByRole<HTMLButtonElement>("button", { name: "Apply modifiers" });
    const sidebar = within(screen.getByRole("complementary", { name: "Build stats" }));

    expect(apply.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Custom modifier lines"), {
      target: { value: CUSTOM_MODS },
    });
    expect(apply.disabled).toBe(false);
    fireEvent.click(apply);
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.custom_mod_blocks).toStrictEqual([
        { enabled: true, text: CUSTOM_MODS, title: "Default" },
      ]);
    });
    await vi.waitFor(() => {
      expect(sidebar.getByText("Total Life:").closest(".stat-row")?.textContent).toContain("4,310");
    });
  });

  it("recalculates stats when the bandit changes", async () => {
    const client = await openConfig();
    const base = await lifeOf(client);

    expect(shownEntry("Bandit quest:")).toBe("Kill all");
    chooseListEntry("Bandit quest:", "Help Oak");
    await vi.waitFor(async () => {
      expect(Number(await lifeOf(client)) - Number(base)).toBe(40);
    });
  });

  it("sets pantheon gods and undoes them", async () => {
    const client = await openConfig();

    expect(entries("Major God:")).toStrictEqual([
      "Nothing",
      "Soul of the Brine King",
      "Soul of Lunaris",
      "Soul of Solaris",
      "Soul of Arakaali",
    ]);
    chooseListEntry("Major God:", "Soul of Lunaris");
    await vi.waitFor(() => {
      expect(shownEntry("Major God:")).toBe("Soul of Lunaris");
    });
    chooseListEntry("Minor God:", "Soul of Gruthkul");
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build).toMatchObject({ pantheon_major: "Lunaris", pantheon_minor: "Gruthkul" });
      expect(shownEntry("Minor God:")).toBe("Soul of Gruthkul");
    });

    fireEvent.click(screen.getByRole("button", { name: /undo/iu }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build).toMatchObject({ pantheon_major: "Lunaris", pantheon_minor: null });
    });
  });

  it("keeps rapid back-to-back Bandit and Major God changes without clobbering", async () => {
    const client = await openConfig();
    const choicesSpy = vi.spyOn(client, "setCharacterChoices");

    chooseListEntry("Bandit quest:", "Help Oak");
    chooseListEntry("Major God:", "Soul of Lunaris");

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build).toMatchObject({ bandit: "Oak", pantheon_major: "Lunaris" });
    });
    expect(choicesSpy).toHaveBeenNthCalledWith(1, { bandit: "Oak" });
    expect(choicesSpy).toHaveBeenNthCalledWith(2, { pantheonMajor: "Lunaris" });
  });

  it("rejects unknown bandit and god values", async () => {
    const client = await openConfig();

    await expect(client.setCharacterChoices({})).rejects.toThrow(
      "character choices update requires at least one field",
    );
    await expect(client.setCharacterChoices({ bandit: "Bob" })).rejects.toThrow(
      "unknown bandit 'Bob'",
    );
    await expect(client.setCharacterChoices({ pantheonMajor: "Yugul" })).rejects.toThrow(
      "unknown major god 'Yugul'",
    );
    await expect(client.setCharacterChoices({ pantheonMinor: "Lunaris" })).rejects.toThrow(
      "unknown minor god 'Lunaris'",
    );
  });

  it("hides bandit and pantheon choices for PoE 2", async () => {
    await renderApp();
    await loadData("PoE 2");
    await importBuild(POE2_XML);
    await openConfigTab();

    expect(screen.queryByLabelText("Bandit quest:")).toBeNull();
    expect(screen.queryByLabelText("Major God:")).toBeNull();
  });
});

describe(CustomModifiers, () => {
  it("puts each section in its column of upstream", async () => {
    await openConfig();
    const columns = [...document.querySelectorAll<HTMLElement>(".config-section")].map(
      (section) => section.dataset["column"],
    );
    expect(columns).toStrictEqual(["1", "2", "1", "3"]);
  });

  it("lets a decimal field take any decimal", () => {
    const onCommit = vi.fn<(value: number) => Promise<boolean>>().mockResolvedValue(true);
    render(createElement(ConfigNumberInput, { integer: false, name: "Rate", onCommit, value: "" }));
    expect(screen.getByLabelText<HTMLInputElement>("Rate").step).toBe("any");
  });

  it("keeps Apply disabled for an unchanged empty Default custom modifier block", () => {
    const onApply = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    render(
      createElement(CustomModifiers, {
        draftScope: "1",
        draftSlot: {
          clear: vi.fn<() => void>(),
          has: vi.fn<() => boolean>(),
          read: vi.fn<() => undefined>(),
          write: vi.fn<() => void>(),
        },
        onApply,
        saved: [{ enabled: true, text: "", title: "Default" }],
      }),
    );
    const apply = screen.getByRole<HTMLButtonElement>("button", { name: "Apply modifiers" });
    expect(apply.disabled).toBe(true);
  });
});
