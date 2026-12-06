// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { CustomModifiers } from "../tabs/config/CustomModifiers";
import type { IpcClient } from "../backend/types";
import { createElement } from "react";

const CUSTOM_MODS = "+100 to maximum Life\n50% increased Fire Damage";

async function openConfig(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Config");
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

function choice(label: string): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>(label);
}

async function lifeOf(client: IpcClient): Promise<number | null | undefined> {
  const build = await currentBuild(client);
  return build.stats["Life"];
}

function bossTier(): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>("Enemy boss tier");
}

describe("config tab", () => {
  it("sets the boss tier", async () => {
    const client = await openConfig();

    expect([...bossTier().options].map((option) => option.value)).toStrictEqual([
      "None",
      "Boss",
      "Pinnacle",
      "Uber",
    ]);
    fireEvent.change(bossTier(), { target: { value: "Uber" } });
    await expectConfig(client, "enemyIsBoss", "Uber");
    await vi.waitFor(() => {
      expect(bossTier().value).toBe("Uber");
    });
  });

  it.each([
    ["250", "100"],
    ["-4", "1"],
    ["12.6", "13"],
  ])("clamps enemy level %s to %s", async (typed, saved) => {
    const client = await openConfig();
    const level = screen.getByLabelText("Enemy level");

    fireEvent.change(level, { target: { value: typed } });
    fireEvent.blur(level);
    await vi.waitFor(async () => {
      await expect(configValue(client, "enemyLevel")).resolves.toBe(saved);
    });
  });

  it("toggles the common combat conditions in groups", async () => {
    const client = await openConfig();
    const legends = screen
      .getAllByRole("group")
      .map((group) => group.querySelector("legend")?.textContent);

    expect(legends).toStrictEqual(
      expect.arrayContaining(["Enemy preset", "Charges", "Buffs", "Enemy", "Player"]),
    );
    fireEvent.click(screen.getByLabelText("Onslaught"));
    fireEvent.click(screen.getByLabelText("Enemy is Shocked"));
    await expectConfig(client, "buffOnslaught", "true");
    await expectConfig(client, "conditionEnemyShocked", "true");
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Onslaught").checked).toBe(true);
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
      expect(sidebar.getByText("Life").closest(".stat-row")?.textContent).toContain("4,310");
    });
  });

  it("keeps other config inputs in the general list", async () => {
    await openConfig();
    const table = within(screen.getByRole("table"));

    expect(table.queryByText("enemyIsBoss")).toBeNull();
    expect(table.queryByText("usePowerCharges")).toBeNull();
    expect(screen.getByText("No other config options set.")).toBeInstanceOf(HTMLElement);
  });

  it("recalculates stats when the bandit changes", async () => {
    const client = await openConfig();
    const base = await lifeOf(client);

    expect(choice("Bandit quest").value).toBe("None");
    fireEvent.change(choice("Bandit quest"), { target: { value: "Oak" } });
    await vi.waitFor(async () => {
      expect(Number(await lifeOf(client)) - Number(base)).toBe(40);
    });
  });

  it("sets pantheon gods and undoes them", async () => {
    const client = await openConfig();

    expect([...choice("Major God").options].map((option) => option.value)).toStrictEqual([
      "None",
      "TheBrineKing",
      "Lunaris",
      "Solaris",
      "Arakaali",
    ]);
    fireEvent.change(choice("Major God"), { target: { value: "Lunaris" } });
    await vi.waitFor(() => {
      expect(choice("Major God").value).toBe("Lunaris");
    });
    fireEvent.change(choice("Minor God"), { target: { value: "Gruthkul" } });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build).toMatchObject({ pantheon_major: "Lunaris", pantheon_minor: "Gruthkul" });
      expect(choice("Minor God").value).toBe("Gruthkul");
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

    fireEvent.change(choice("Bandit quest"), { target: { value: "Oak" } });
    fireEvent.change(choice("Major God"), { target: { value: "Lunaris" } });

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
    openTab("Config");

    expect(screen.queryByLabelText("Bandit quest")).toBeNull();
    expect(screen.queryByLabelText("Major God")).toBeNull();
  });
});

describe(CustomModifiers, () => {
  it("keeps Apply disabled for an unchanged empty Default custom modifier block", () => {
    const onApply = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    render(
      createElement(CustomModifiers, {
        draftScope: "1",
        draftSlot: { read: vi.fn<() => undefined>(), write: vi.fn<() => void>() },
        onApply,
        saved: [{ enabled: true, text: "", title: "Default" }],
      }),
    );
    const apply = screen.getByRole<HTMLButtonElement>("button", { name: "Apply modifiers" });
    expect(apply.disabled).toBe(true);
  });
});

function switchGame(game: "PoE 1" | "PoE 2"): void {
  const switcher = within(screen.getByRole("group", { name: "Game switcher" }));
  fireEvent.click(switcher.getByRole("button", { name: game }));
}

function customModLines(): string {
  return screen.getByLabelText<HTMLTextAreaElement>("Custom modifier lines").value;
}

/** Types a custom modifier draft, then switches to PoE 2, which has no build, and back. */
async function typeDraftAndSwitchGames(draft: string): Promise<void> {
  fireEvent.change(screen.getByLabelText("Custom modifier lines"), { target: { value: draft } });
  switchGame("PoE 2");
  await vi.waitFor(() => {
    expect(screen.queryByLabelText("Custom modifier lines")).toBeNull();
  });
  switchGame("PoE 1");
  await screen.findByLabelText("Custom modifier lines");
}

describe("custom modifier draft across a game switch", () => {
  it("hides the draft of an unmodified PoE 1 build in PoE 2 and keeps it", async () => {
    await openConfig();
    await typeDraftAndSwitchGames("+5 to Strength");
    expect(customModLines()).toBe("+5 to Strength");
    expect(screen.getByText("Unsaved draft")).toBeInstanceOf(HTMLElement);
  });

  it("keeps the draft of applied PoE 1 modifiers through PoE 2", async () => {
    const client = await openConfig();
    fireEvent.change(screen.getByLabelText("Custom modifier lines"), {
      target: { value: CUSTOM_MODS },
    });
    fireEvent.click(screen.getByRole("button", { name: "Apply modifiers" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.custom_mod_blocks).toHaveLength(1);
    });
    const draft = `${CUSTOM_MODS}\n+5 to Strength`;
    await typeDraftAndSwitchGames(draft);
    expect(customModLines()).toBe(draft);
    expect(screen.getByText("Unsaved draft")).toBeInstanceOf(HTMLElement);
  });
});
