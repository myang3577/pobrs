// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type { BuildView, GemView, IpcClient, UpdateGemInput } from "../../backend/types";
import {
  POE1_XML,
  createDeferred,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { EnemyPreset } from "../../tabs/config/EnemyPreset";
import { GemRow } from "../../tabs/skills/GemRow";
import { normalizeBossTier } from "../../tabs/config/config-controls";
import { updateGem } from "../../backend/mock-edits";
import { updateItemText } from "../../backend/mock-build/items";

const TIERS = ["None", "Boss", "Pinnacle", "Uber"];
const UNSET_LEVEL_GEM: GemView = {
  count: 1,
  enabled: true,
  is_support: false,
  level: null,
  name_spec: "Frostblink",
  part_count: 0,
  quality: 0,
  skill_mine_count: null,
  skill_part: null,
  skill_stage_count: null,
};

function renderPreset(boss: string | undefined): HTMLSelectElement {
  render(
    <EnemyPreset
      boss={boss}
      level="84"
      disabled={false}
      onChange={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      onRemove={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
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

  it("preserves rapid back-to-back gem level and quality edits", async () => {
    const client = await openLoaded("Skills");
    const origUpdateGem = client.updateGem.bind(client);
    const pendingLevel = createDeferred<boolean>();
    const updateGemSpy = vi.spyOn(client, "updateGem").mockImplementationOnce(async (input) => {
      await pendingLevel.promise;
      return origUpdateGem(input);
    });

    const level = screen.getByLabelText<HTMLInputElement>("Level of Cleave");
    const quality = screen.getByLabelText<HTMLInputElement>("Quality of Cleave");

    fireEvent.change(level, { target: { value: "21" } });
    fireEvent.blur(level);
    fireEvent.change(quality, { target: { value: "15" } });
    fireEvent.keyDown(quality, { key: "Enter" });

    await vi.waitFor(() => {
      expect(updateGemSpy).toHaveBeenCalledExactlyOnceWith({
        gemIndex: 0,
        groupIndex: 0,
        level: 21,
      });
    });

    pendingLevel.resolve(true);
    await vi.waitFor(() => {
      expect(updateGemSpy).toHaveBeenCalledTimes(2);
    });
    expect(updateGemSpy).toHaveBeenNthCalledWith(2, {
      gemIndex: 0,
      groupIndex: 0,
      quality: 15,
    });
    await vi.waitFor(async () => {
      const gemAfterBoth = await firstGem(client);
      expect(gemAfterBoth?.level).toBe(21);
      expect(gemAfterBoth?.quality).toBe(15);
    });
  });

  it("keeps omitted gem level when editing only quality", async () => {
    const client = await openLoaded("Skills");
    const base = await currentBuild(client);
    const onUpdateGem = vi.fn<(input: UpdateGemInput) => Promise<boolean>>(async () => true);
    const onToggleGem = vi.fn<() => Promise<boolean>>(async () => true);
    const onRemoveGem = vi.fn<() => Promise<boolean>>(async () => true);
    render(
      <ul>
        <GemRow
          game="poe1"
          gem={UNSET_LEVEL_GEM}
          groupIndex={0}
          gemIndex={0}
          onToggleGem={onToggleGem}
          onUpdateGem={onUpdateGem}
          onSetGemSkillPart={onToggleGem}
          onRemoveGem={onRemoveGem}
        />
      </ul>,
    );
    const frostQuality = screen.getByLabelText<HTMLInputElement>("Quality of Frostblink");
    fireEvent.change(frostQuality, { target: { value: "20" } });
    fireEvent.keyDown(frostQuality, { key: "Enter" });
    await vi.waitFor(() => {
      expect(onUpdateGem).toHaveBeenCalledExactlyOnceWith({
        gemIndex: 0,
        groupIndex: 0,
        quality: 20,
      });
    });
    const buildWithUnset: BuildView = {
      ...base,
      skills: [
        {
          active_skill_gems: [0],
          active_skills: ["Frostblink"],
          enabled: true,
          gems: [UNSET_LEVEL_GEM],
          group_count: null,
          imbued_support: null,
          include_in_full_dps: false,
          label: null,
          main_active_skill: 1,
          slot: null,
          source: null,
          spirit_reservation_active: null,
          spirit_reserved_flat: null,
          spirit_reserved_percent: null,
        },
      ],
    };
    const updatedUnset = updateGem(buildWithUnset, { gemIndex: 0, groupIndex: 0, quality: 20 });
    expect(updatedUnset.skills[0]?.gems[0]?.level).toBeNull();
    expect(updatedUnset.skills[0]?.gems[0]?.quality).toBe(20);
  });

  it("edits the raw text of an equipped item via updateItemText and guards double submit", async () => {
    const client = await openLoaded("Items");
    const equipSpy = vi.spyOn(client, "equipCustomItem");
    const updateItemSpy = vi.spyOn(client, "updateItemText");
    const pendingSave = createDeferred<BuildView>();
    updateItemSpy.mockImplementationOnce(async () => pendingSave.promise);

    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    const editor = screen.getByLabelText<HTMLTextAreaElement>("Edit item text");
    const save = screen.getByRole<HTMLButtonElement>("button", { name: "Save item" });
    const cancel = screen.getByRole<HTMLButtonElement>("button", { name: "Cancel" });
    expect(save.disabled).toBe(true);

    const nextText = `${editor.value}\n+7 to Dexterity`;
    fireEvent.change(editor, { target: { value: nextText } });
    fireEvent.click(save);
    fireEvent.click(save);
    fireEvent.submit(screen.getByRole("form", { name: "Edit item" }));

    await vi.waitFor(() => {
      expect(updateItemSpy).toHaveBeenCalledExactlyOnceWith("Ring 1", nextText);
    });
    expect(save.disabled).toBe(true);
    expect(cancel.disabled).toBe(true);
    expect(equipSpy).not.toHaveBeenCalled();

    const base = await currentBuild(client);
    pendingSave.resolve(updateItemText(base, "Ring 1", nextText));
    await vi.waitFor(() => {
      expect(screen.getByLabelText("Item text").textContent).toContain("+7 to Dexterity");
    });
  });

  it("preserves inactive flag when editing an inactive flask's text", async () => {
    const client = await openLoaded("Items");
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Flask 1" } });
    fireEvent.change(screen.getByLabelText("Custom item text"), {
      target: { value: "Rarity: MAGIC\nGranite Flask\n+1500 to Armour" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));
    const activeBox = await screen.findByLabelText<HTMLInputElement>("Active Flask 1");
    fireEvent.click(activeBox);
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Active Flask 1").checked).toBe(false);
    });

    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    const editor = screen.getByLabelText<HTMLTextAreaElement>("Edit item text");
    fireEvent.change(editor, {
      target: { value: "Rarity: MAGIC\nGranite Flask\n+2000 to Armour" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save item" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      const flask = build.items.find((item) => item.slot === "Flask 1");
      expect(flask?.raw).toContain("+2000 to Armour");
      expect(flask?.active).toBe(false);
    });
    expect(screen.getByLabelText<HTMLInputElement>("Active Flask 1").checked).toBe(false);
  });

  it("re-enables ItemEditor controls after a failed save", async () => {
    const client = await openLoaded("Items");
    vi.spyOn(client, "updateItemText").mockRejectedValueOnce(new Error("save failed"));

    fireEvent.click(screen.getByRole("button", { name: "Edit item text" }));
    const retryEditor = screen.getByLabelText<HTMLTextAreaElement>("Edit item text");
    fireEvent.change(retryEditor, {
      target: { value: `${retryEditor.value}\n+8 to Intelligence` },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save item" }));

    await screen.findByRole("alert");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Save item" }).disabled).toBe(
      false,
    );
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Cancel" }).disabled).toBe(false);
  });
});
