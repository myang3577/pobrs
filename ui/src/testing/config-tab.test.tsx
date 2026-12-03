// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentBuild, importBuild, loadData, openTab, renderApp } from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../backend/types";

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
    await expectConfig(client, "customMods", CUSTOM_MODS);
    await vi.waitFor(() => {
      expect(sidebar.getByText("Life").parentElement?.textContent).toContain("4,310");
    });
  });

  it("keeps other config inputs in the general list", async () => {
    await openConfig();
    const table = within(screen.getByRole("table"));

    expect(table.queryByText("enemyIsBoss")).toBeNull();
    expect(table.queryByText("usePowerCharges")).toBeNull();
    expect(screen.getByText("No other config options set.")).toBeInstanceOf(HTMLElement);
  });
});
