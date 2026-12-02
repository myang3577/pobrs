// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemView, IpcClient } from "../../backend/types";
import { POE1_XML, currentBuild, importBuild, loadData, openTab, renderApp } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { EnemyPreset } from "../../tabs/config/EnemyPreset";
import { normalizeBossTier } from "../../tabs/config/config-controls";

const TIERS = ["None", "Boss", "Pinnacle", "Uber"];

function renderPreset(boss: string | undefined): HTMLSelectElement {
  render(
    <EnemyPreset
      boss={boss}
      level="84"
      disabled={false}
      onChange={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
    />,
  );
  return screen.getByLabelText<HTMLSelectElement>("Enemy boss tier");
}

function optionValues(select: HTMLSelectElement): string[] {
  return [...select.options].map((option) => option.value);
}

async function firstGem(client: IpcClient): Promise<GemView | undefined> {
  const build = await currentBuild(client);
  return build.skills[0]?.gems[0];
}

async function openLoaded(tab: string): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab(tab);
  return client;
}

describe("legacy enemyIsBoss tiers", () => {
  it.each([
    ["Shaper", "Pinnacle"],
    ["Sirus", "Pinnacle"],
    ["Uber Atziri", "Boss"],
    ["uber atziri", "Boss"],
    ["boss", "Boss"],
    ["Uber", "Uber"],
    [undefined, "Pinnacle"],
  ])("maps %s to %s in the select", (saved, tier) => {
    expect(normalizeBossTier(saved)).toBe(tier);
    const select = renderPreset(saved);
    expect(select.value).toBe(tier);
    expect(optionValues(select)).toStrictEqual(TIERS);
  });

  it("shows an unknown tier as its own option instead of None", () => {
    const select = renderPreset("Custom Tier");
    expect(select.value).toBe("Custom Tier");
    expect(optionValues(select)).toStrictEqual([...TIERS, "Custom Tier"]);
  });
});

describe("gem and item editing", () => {
  it("commits gem level and quality and undoes the edits", async () => {
    const client = await openLoaded("Skills");
    const before = await firstGem(client);
    expect(before?.name_spec).toBe("Cleave");
    const level = screen.getByLabelText<HTMLInputElement>("Level of Cleave");
    const quality = screen.getByLabelText<HTMLInputElement>("Quality of Cleave");

    fireEvent.change(level, { target: { value: "55" } });
    fireEvent.blur(level);
    await vi.waitFor(async () => {
      const gem = await firstGem(client);
      expect(gem?.level).toBe(40);
    });
    fireEvent.change(quality, { target: { value: "23" } });
    fireEvent.keyDown(quality, { key: "Enter" });
    await vi.waitFor(async () => {
      const gem = await firstGem(client);
      expect(gem?.quality).toBe(23);
    });

    await client.undoBuild();
    await client.undoBuild();
    await expect(firstGem(client)).resolves.toStrictEqual(before);
  });

  it("edits the raw text of an equipped item", async () => {
    const client = await openLoaded("Items");
    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    const editor = screen.getByLabelText<HTMLTextAreaElement>("Edit item text");
    const save = screen.getByRole<HTMLButtonElement>("button", { name: "Save item" });
    expect(save.disabled).toBe(true);

    fireEvent.change(editor, { target: { value: `${editor.value}\n+7 to Dexterity` } });
    fireEvent.click(save);
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.items[0]?.raw).toContain("+7 to Dexterity");
    });
    await vi.waitFor(() => {
      expect(screen.getByLabelText("Item text").textContent).toContain("+7 to Dexterity");
    });
  });
});
