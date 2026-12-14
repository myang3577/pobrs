import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ItemSetManager } from "./ItemSetManager";
import type { SharedItemSetCommands } from "../../../backend/build-files/item-sets/types";
import { createElement } from "react";
import { dragSet } from "../set-test-support";

const SOURCE = { id: 1, title: "Leveling" };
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

function renderItemManager(): {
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
        sets: [SOURCE],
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
  it("copies sets in both directions", async () => {
    const { commands, onAdd } = renderItemManager();
    const sharedRow = await copyToLibrary();
    expect(commands.shareItemSet).toHaveBeenCalledWith(SOURCE.id, FIRST_POSITION);
    dragSet(sharedRow, screen.getByRole("listbox", { name: "Item Sets" }));
    expect(onAdd).toHaveBeenCalledWith(SHARED.id, SECOND_POSITION);
  });

  it("asks before removing a shared set", async () => {
    const { commands } = renderItemManager();
    fireEvent.keyDown(await copyToLibrary(), { key: "Delete" });
    expect(
      screen.getByText("Are you sure you want to delete 'Leveling' from the shared item set list?"),
    ).toBeDefined();
    expect(commands.editSharedItemSet).not.toHaveBeenCalled();
  });
});
