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
import {
  editDisplayItemText,
  equipCustomItem,
  openSlotItem,
  saveDisplayItem,
} from "../fixtures/items-ui";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { GemRow } from "../../tabs/skills/gem-row/GemRow";
import { plainGem } from "../fixtures/gems";
import { slotItemText } from "../fixtures/display-item";
import { updateGem } from "../../backend/mock-edits";

const UNSET_LEVEL_GEM: GemView = { ...plainGem("Frostblink"), level: null };

function buildWithUnsetGem(base: BuildView): BuildView {
  const [firstGroup] = base.skills;
  if (firstGroup === undefined) {
    throw new Error("missing demo group");
  }
  const group = {
    ...firstGroup,
    active_skill_gems: [0],
    active_skill_part_counts: [0],
    active_skills: ["Frostblink"],
    gems: [UNSET_LEVEL_GEM],
  };
  return { ...base, skills: [group] };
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
    const updatedUnset = updateGem(buildWithUnsetGem(base), {
      gemIndex: 0,
      groupIndex: 0,
      quality: 20,
    });
    expect(updatedUnset.skills[0]?.gems[0]?.level).toBeNull();
    expect(updatedUnset.skills[0]?.gems[0]?.quality).toBe(20);
  });

  it("saves the display item once while a save is pending", async () => {
    const client = await openLoaded("Items");
    const original = client.saveDisplayItem.bind(client);
    const saveSpy = vi.spyOn(client, "saveDisplayItem");
    const gate = createDeferred<boolean>();
    saveSpy.mockImplementationOnce(async () => {
      await gate.promise;
      return original();
    });

    const panel = await openSlotItem("Ring 1");
    await editDisplayItemText(panel, "Doom Bite\nSteel Ring\n+7 to Dexterity");
    const save = within(panel).getByRole<HTMLButtonElement>("button", { name: "Save" });
    fireEvent.click(save);
    fireEvent.click(save);
    await vi.waitFor(() => {
      expect(saveSpy).toHaveBeenCalledExactlyOnceWith();
    });
    fireEvent.click(save);
    expect(saveSpy).toHaveBeenCalledExactlyOnceWith();
    expect(save.disabled).toBe(true);
    expect(within(panel).getByRole<HTMLButtonElement>("button", { name: "Cancel" }).disabled).toBe(
      true,
    );

    gate.resolve(true);
    await vi.waitFor(async () => {
      await expect(slotItemText(client, "Ring 1")).resolves.toContain("+7 to Dexterity");
    });
  });

  it("keeps an inactive flask inactive when its text is saved", async () => {
    const client = await openLoaded("Items");
    await equipCustomItem(
      "Flask 1",
      "Rarity: MAGIC\nGranite Flask\n+1500 to Armour",
      "Granite Flask",
    );
    const activeBox = screen.getByLabelText<HTMLInputElement>("Activate Flask 1");
    await vi.waitFor(() => {
      expect(activeBox.disabled).toBe(false);
    });
    fireEvent.click(activeBox);
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Activate Flask 1").checked).toBe(false);
    });

    const panel = await openSlotItem("Flask 1");
    await editDisplayItemText(panel, "Granite Flask\n+2000 to Armour");
    await saveDisplayItem();

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      const flask = build.items.find((item) => item.slot === "Flask 1");
      expect(flask?.raw).toContain("+2000 to Armour");
      expect(flask?.active).toBe(false);
    });
    expect(screen.getByLabelText<HTMLInputElement>("Activate Flask 1").checked).toBe(false);
  });

  it("re-enables the display item buttons after a failed save", async () => {
    const client = await openLoaded("Items");
    vi.spyOn(client, "saveDisplayItem").mockRejectedValueOnce(new Error("save failed"));

    const panel = await openSlotItem("Ring 1");
    fireEvent.click(within(panel).getByRole("button", { name: "Save" }));

    await screen.findByRole("alert");
    expect(within(panel).getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled).toBe(
      false,
    );
    expect(within(panel).getByRole<HTMLButtonElement>("button", { name: "Cancel" }).disabled).toBe(
      false,
    );
  });
});
