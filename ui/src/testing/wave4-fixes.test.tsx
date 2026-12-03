// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Test mocks require async signatures without await.
/* oxlint-disable typescript/require-await */

import { POE1_XML, currentBuild, importBuild, loadData, nodePoint, openTab } from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { AddSkillGroupForm } from "../tabs/skills/AddSkillGroupForm";
import { App } from "../App";
import type { BuildView } from "../backend/types";
import { TreeTooltip } from "../tree/overlay/TreeTooltip";
import { createElement } from "react";
import { createMockClient } from "../backend/mock-backend";

interface Deferred<TValue> {
  readonly promise: Promise<TValue>;
  readonly resolve: (value: TValue) => void;
}

function createDeferred<TValue>(): Deferred<TValue> {
  const holder: { finish?: (value: TValue) => void } = {};
  // oxlint-disable-next-line promise/avoid-new
  const promise = new Promise<TValue>((resolve) => {
    holder.finish = resolve;
  });
  function finish(value: TValue): void {
    holder.finish?.(value);
  }
  return { promise, resolve: finish };
}

async function renderLoadedPoe1(): Promise<ReturnType<typeof createMockClient>> {
  const client = createMockClient();
  render(createElement(App, { client }));
  await screen.findByText("Game data: Not Loaded");
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  return client;
}

describe("wave 4 UI P1 and P2 fixes", () => {
  it("rounds header level, reverts invalid/failed ConfigNumberInput drafts, and deduplicates Enter+blur", async () => {
    const client = await renderLoadedPoe1();
    const setHeaderSpy = vi.spyOn(client, "setBuildHeader");

    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(level, { target: { value: "50.5" } });
    fireEvent.blur(level);
    await screen.findByText("Marauder / Juggernaut · Lv 51");
    expect(setHeaderSpy.mock.calls[0]?.[0].level).toBe(51);

    // Invalid empty input reverts draft to current saved level without calling backend.
    const updatedLevel = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(updatedLevel, { target: { value: "" } });
    fireEvent.blur(updatedLevel);
    expect(updatedLevel.value).toBe("51");
    expect(setHeaderSpy.mock.calls).toStrictEqual([[expect.objectContaining({ level: 51 })]]);

    // Failed commit reverts draft and Enter + blur fires only once while pending.
    const pending = createDeferred<BuildView>();
    setHeaderSpy.mockImplementationOnce(async () => pending.promise);
    fireEvent.change(updatedLevel, { target: { value: "60" } });
    fireEvent.keyDown(updatedLevel, { key: "Enter" });
    fireEvent.blur(updatedLevel);
    await vi.waitFor(() => {
      expect(setHeaderSpy).toHaveBeenCalledTimes(2);
    });
    pending.resolve(await currentBuild(client));

    setHeaderSpy.mockRejectedValueOnce(new Error("rejected header"));
    fireEvent.change(updatedLevel, { target: { value: "70" } });
    fireEvent.blur(updatedLevel);
    await screen.findByRole("alert");
    expect(updatedLevel.value).toBe("51");
  });

  it("normalizes non-standard bandit and clamps/defaults AddGemForm integers", async () => {
    const client = await renderLoadedPoe1();
    const current = await currentBuild(client);
    const getBuildSpy = vi.spyOn(client, "getBuildView");
    getBuildSpy.mockResolvedValue({ ...current, bandit: "Kill All" });
    const setHeaderSpy = vi.spyOn(client, "setBuildHeader");

    // Re-import triggers refresh with non-standard bandit.
    await importBuild(POE1_XML);
    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(level, { target: { value: "88" } });
    fireEvent.blur(level);
    await vi.waitFor(() => {
      expect(setHeaderSpy).toHaveBeenCalledWith(
        expect.objectContaining({ bandit: null, level: 88 }),
      );
    });

    getBuildSpy.mockRestore();
    openTab("Skills");
    const addGemSpy = vi.spyOn(client, "addGem");
    fireEvent.change(screen.getByLabelText("Gem name for Main"), { target: { value: "Grace" } });
    fireEvent.change(screen.getByLabelText("Gem level for Main"), { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Gem quality for Main"), {
      target: { value: "-3.4" },
    });
    fireEvent.submit(screen.getByLabelText("Gem name for Main"));
    await vi.waitFor(() => {
      expect(addGemSpy).toHaveBeenCalledWith({
        groupIndex: 0,
        level: 20,
        nameSpec: "Grace",
        quality: 0,
      });
    });
  });

  it("preserves form inputs when equipCustomItem, addGem, or addSkillGroup fails", async () => {
    const client = await renderLoadedPoe1();
    vi.spyOn(client, "equipCustomItem").mockRejectedValueOnce(new Error("equip failed"));
    vi.spyOn(client, "addSkillGroup").mockRejectedValueOnce(new Error("group failed"));
    vi.spyOn(client, "addGem").mockRejectedValueOnce(new Error("gem failed"));

    openTab("Items");
    const itemBox = screen.getByLabelText<HTMLTextAreaElement>("Custom item text");
    fireEvent.change(itemBox, {
      target: {
        value: "Item Class: Belts\nRarity: RARE\nTest Belt\nLeather Belt\n--------\n+10 Life",
      },
    });
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));
    await screen.findByRole("alert");
    expect(itemBox.value).toContain("Test Belt");

    openTab("Skills");
    const groupInput = screen.getByLabelText<HTMLInputElement>("New group label");
    fireEvent.change(groupInput, { target: { value: "Aura Setup" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    await screen.findByRole("alert");
    expect(groupInput.value).toBe("Aura Setup");

    const gemInput = screen.getByLabelText<HTMLInputElement>("Gem name for Main");
    fireEvent.change(gemInput, { target: { value: "Determination" } });
    fireEvent.submit(gemInput);
    await screen.findByRole("alert");
    expect(gemInput.value).toBe("Determination");
  });

  it("clears stale node hover diff on toggle, blocks non-left click, and clears hover on wheel", async () => {
    const client = await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("keystone");

    // Non-left mouse buttons do not allocate.
    fireEvent.mouseDown(canvas, { ...point, button: 2 });
    fireEvent.mouseUp(canvas, { ...point, button: 2 });
    const afterRightClick = await currentBuild(client);
    expect(afterRightClick.allocated_nodes).toStrictEqual([1, 2, 3, 4]);

    // Hover shows Allocate diff; clicking immediately clears stale Allocate diff.
    fireEvent.mouseMove(canvas, point);
    const tooltip = await screen.findByRole("tooltip");
    await vi.waitFor(() => {
      expect(tooltip.textContent).toContain("Allocate:");
    });
    fireEvent.mouseDown(canvas, { ...point, button: 0 });
    fireEvent.mouseUp(canvas, { ...point, button: 0 });
    await vi.waitFor(() => {
      expect(tooltip.textContent).not.toContain("Allocate:");
    });
    await vi.waitFor(() => {
      expect(tooltip.textContent).toContain("Unallocate:");
    });

    // Wheel zoom clears hover tooltip.
    canvas.dispatchEvent(
      new WheelEvent("wheel", { bubbles: true, cancelable: true, deltaY: -100 }),
    );
    await vi.waitFor(() => {
      expect(screen.queryByRole("tooltip")).toBeNull();
    });

    // Reset view, then consecutive mousemove drag events accumulate pan deltas (+120px).
    fireEvent.click(screen.getByRole("button", { name: "Reset view" }));
    fireEvent.mouseDown(canvas, { button: 0, clientX: 200, clientY: 200 });
    fireEvent.mouseMove(canvas, { clientX: 260, clientY: 200 });
    fireEvent.mouseMove(canvas, { clientX: 320, clientY: 200 });
    fireEvent.mouseUp(canvas, { clientX: 320, clientY: 200 });
    const pannedPoint = { button: 0, clientX: point.clientX + 120, clientY: point.clientY };
    fireEvent.mouseDown(canvas, pannedPoint);
    fireEvent.mouseUp(canvas, pannedPoint);
    await vi.waitFor(async () => {
      const afterPanClick = await currentBuild(client);
      // The first click allocated the path 5, 6. The click after the pan unallocates the keystone.
      expect(afterPanClick.allocated_nodes).toStrictEqual([1, 2, 3, 4, 5]);
    });
  });

  it("formats MovementSpeedMod as percentage in TreeTooltip", () => {
    render(
      createElement(TreeTooltip, {
        containerSize: { height: 600, width: 800 },
        hover: {
          node: {
            ascendancy: false,
            ascendancy_name: null,
            id: 1,
            kind: "normal",
            mastery_effects: [],
            name: "Fleetfoot",
            stats: [],
            x: 0,
            y: 0,
          },
          point: { x: 10, y: 10 },
        },
        pathLength: 0,
        preview: {
          allocated: true,
          deltas: [{ after: 1.04, before: 1, delta: 0.04, stat: "MovementSpeedMod" }],
          node_id: 1,
        },
      }),
    );
    expect(screen.getByRole("tooltip").textContent).toContain("+4% MovementSpeedMod");
  });

  it("runs edits in order and skips redundant tree fetches on inactive load", async () => {
    const client = createMockClient();
    const getTreeSpy = vi.spyOn(client, "getTreeViewportData");
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");

    await loadData("PoE 1");
    await importBuild(POE1_XML);
    const callCountBeforeInactiveLoad = getTreeSpy.mock.calls.length;

    // Loading inactive PoE 2 data while PoE 1 is active must not refetch PoE 1 tree.
    await loadData("PoE 2");
    expect(getTreeSpy).toHaveBeenCalledTimes(callCountBeforeInactiveLoad);

    // Edits run in call order: the slower first edit finishes before the second one starts.
    const base = await currentBuild(client);
    const firstEdit = createDeferred<BuildView>();
    const toggleSpy = vi.spyOn(client, "toggleSkillGroup");
    toggleSpy
      .mockImplementationOnce(async () => firstEdit.promise)
      .mockResolvedValueOnce({ ...base, notes: "newer-edit" });

    openTab("Skills");
    const checkbox = screen.getByLabelText("Enable skill group Main");
    fireEvent.click(checkbox);
    fireEvent.click(checkbox);
    await vi.waitFor(() => {
      expect(toggleSpy).toHaveBeenCalledExactlyOnceWith(0);
    });
    expect(toggleSpy).toHaveBeenCalledExactlyOnceWith(0);
    firstEdit.resolve({ ...base, notes: "first-edit" });
    await vi.waitFor(() => {
      expect(toggleSpy).toHaveBeenCalledTimes(2);
    });
    // The newer edit result is the last one, so it stays.
    await vi.waitFor(() => {
      openTab("Notes");
      expect(screen.getByLabelText<HTMLTextAreaElement>("Build notes").value).toBe("newer-edit");
    });
  });

  it("updates PoE 2 slots and resets incompatible slot selection when switching games", async () => {
    const onAddGroup = vi.fn<() => Promise<boolean>>(async () => true);
    const { rerender } = render(
      createElement(AddSkillGroupForm, { canEdit: true, game: "poe2", onAddGroup }),
    );

    const slotSelect = screen.getByLabelText<HTMLSelectElement>("New group slot");
    expect(screen.queryByRole("option", { name: "Flask 3" })).toBeNull();
    expect(screen.getByRole("option", { name: "Ring 3" })).toBeInstanceOf(HTMLOptionElement);
    expect(screen.getByRole("option", { name: "Charm 1" })).toBeInstanceOf(HTMLOptionElement);
    fireEvent.change(slotSelect, { target: { value: "Charm 1" } });
    expect(slotSelect.value).toBe("Charm 1");

    // Switching game prop while mounted resets incompatible PoE 2 slot to None.
    rerender(createElement(AddSkillGroupForm, { canEdit: true, game: "poe1", onAddGroup }));
    expect(slotSelect.value).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    await vi.waitFor(() => {
      expect(onAddGroup).toHaveBeenCalledWith(null, null);
    });
  });
});
