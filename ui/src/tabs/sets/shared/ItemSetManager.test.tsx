import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ItemSetManager } from "./ItemSetManager";
import type { ItemSetSummary } from "../../../backend/types";
import type { SharedItemSetCommands } from "../../../backend/build-files/item-sets/types";
import { createElement } from "react";
import { dragSet } from "../set-test-support";

const SOURCE = { id: 1, slots: ["Weapon 1: Starforge", "Ring 1: Doom Bite"], title: "Leveling" };
const EMPTY = { id: 2, slots: [], title: "Empty" };
const SHARED = { id: 2, slots: ["Ring 1: Doom Bite"], title: SOURCE.title };
const FIRST_POSITION = 1;
const SECOND_POSITION = 2;

function mockBuildEdit(): ReturnType<
  typeof vi.fn<(id: number, position: number) => Promise<boolean>>
> {
  return vi.fn<(id: number, position: number) => Promise<boolean>>().mockResolvedValue(true);
}

function mockCommands(): {
  readonly editSharedItemSet: ReturnType<typeof vi.fn<SharedItemSetCommands["editSharedItemSet"]>>;
  readonly listSharedItemSets: ReturnType<
    typeof vi.fn<SharedItemSetCommands["listSharedItemSets"]>
  >;
  readonly shareItemSet: ReturnType<typeof vi.fn<SharedItemSetCommands["shareItemSet"]>>;
} {
  return {
    editSharedItemSet: vi.fn<SharedItemSetCommands["editSharedItemSet"]>().mockResolvedValue([]),
    listSharedItemSets: vi.fn<SharedItemSetCommands["listSharedItemSets"]>().mockResolvedValue([]),
    shareItemSet: vi.fn<SharedItemSetCommands["shareItemSet"]>().mockResolvedValue([SHARED]),
  };
}

function renderItemManager(sets: readonly ItemSetSummary[] = [SOURCE]): {
  readonly commands: ReturnType<typeof mockCommands>;
  readonly onAdd: ReturnType<typeof mockBuildEdit>;
} {
  const done = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const onAdd = mockBuildEdit();
  const commands = mockCommands();
  render(
    createElement(ItemSetManager, {
      manager: {
        active: SOURCE.id,
        handleClose: vi.fn<() => void>(),
        kind: "item_set",
        onSelect: done,
        operations: {
          onCreate: done,
          onDelete: done,
          onDuplicate: done,
          onMove: done,
          onRename: done,
        },
        sets,
      },
      shared: { commands, game: "poe1", handleAdd: onAdd },
    }),
  );
  return { commands, onAdd };
}

async function copyToLibrary(): Promise<HTMLElement> {
  await screen.findByText(/shared between all of your builds/u);
  const build = screen.getByRole("listbox", { name: "Item Sets" });
  const shared = screen.getByRole("listbox", { name: "Shared item sets" });
  await act(async () => {
    dragSet(within(build).getByRole("option"), shared);
    await Promise.resolve();
  });
  return within(shared).findByRole("option", { name: "Leveling" });
}

describe(ItemSetManager, () => {
  it("shows equipped items in build item set tooltips and notes item retention on delete", () => {
    renderItemManager([SOURCE, EMPTY]);
    const build = screen.getByRole("listbox", { name: "Item Sets" });
    const leveling = within(build).getByRole("option", { name: "Leveling (Current)" });
    const empty = within(build).getByRole("option", { name: "Empty" });

    expect(leveling.getAttribute("title")).toBe("Weapon 1: Starforge\nRing 1: Doom Bite");
    expect(empty.getAttribute("title")).toBeNull();

    fireEvent.click(leveling);
    fireEvent.keyDown(leveling, { key: "Backspace" });
    expect(screen.getByText("Are you sure you want to delete 'Leveling'?")).toBeDefined();
    expect(screen.getByText("This will not delete any items used by the set.")).toBeDefined();
  });

  it("copies sets in both directions", async () => {
    const { commands, onAdd } = renderItemManager();
    const sharedRow = await copyToLibrary();
    expect(commands.shareItemSet).toHaveBeenCalledWith(SOURCE.id, FIRST_POSITION);
    dragSet(sharedRow, screen.getByRole("listbox", { name: "Item Sets" }));
    expect(onAdd).toHaveBeenCalledWith(SHARED.id, SECOND_POSITION);
  });

  it("asks before removing a shared set", async () => {
    const { commands } = renderItemManager();
    const row = await copyToLibrary();
    fireEvent.click(row);
    fireEvent.keyDown(row, { key: "Delete" });
    expect(
      screen.getByText("Are you sure you want to delete 'Leveling' from the shared item set list?"),
    ).toBeDefined();
    expect(commands.editSharedItemSet).not.toHaveBeenCalled();
  });
});
