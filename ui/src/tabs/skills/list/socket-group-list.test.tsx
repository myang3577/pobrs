// Colocated tests for SocketGroupList slot icons and keyboard navigation.

// Null mirrors Rust Option::None, and indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Async mock stubs do not need await.
/* oxlint-disable typescript/require-await */

import type { BuildView, GameAssetManifest, ItemView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { imageSrcs, withManifest } from "../../../assets/ui-art/resolvers/test-helpers";
import type { GroupGemStates } from "../../../backend/types/gems";
import { SocketGroupList } from "./SocketGroupList";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";
import { addSkillGroup } from "../../../backend/mock-edits";
import { parseBuildView } from "../../../backend/validate/build-view";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";

const SLOT_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: {},
  extra_images: [],
  game: "poe1",
  gem_backgrounds: {},
  gem_icons: {},
  tree_sprites: {},
  tree_version: "3_30",
  ui_icons: {
    icon_bow: "ui/icon_bow.png",
    icon_helmet: "ui/icon_helmet.png",
    icon_quiver: "ui/icon_quiver.png",
  },
  upstream_commit: "abc123",
};

const BOW_RAW = "Rarity: RARE\nDoom Wind\nThicket Bow";
const QUIVER_RAW = "Rarity: RARE\nBroad Arrow\nBroadhead Arrow Quiver";

interface EquippedSpec {
  readonly id: number;
  readonly slot: string;
  readonly title: string;
  readonly raw: string;
}

function equippedItem(spec: EquippedSpec): ItemView {
  return {
    active: true,
    craft_state: parseMockItemCraftState("poe1", spec.raw),
    id: spec.id,
    raw: spec.raw,
    slot: spec.slot,
    title: spec.title,
  };
}

function threeGroupBuild(): BuildView {
  let build = parseBuildView(VALID_BUILD_VIEW, "test");
  build = addSkillGroup(build, "Bow Main", "Weapon 1");
  build = addSkillGroup(build, "Offhand", "Weapon 2");
  build = addSkillGroup(build, "Unslotted", null);
  return {
    ...build,
    items: [
      equippedItem({ id: 1, raw: BOW_RAW, slot: "Weapon 1", title: "Doom Wind" }),
      equippedItem({ id: 2, raw: QUIVER_RAW, slot: "Weapon 2", title: "Broad Arrow" }),
    ],
  };
}

async function noopAsync(): Promise<void> {
  return undefined;
}

async function noopBool(): Promise<boolean> {
  return true;
}

async function emptyGemStates(): Promise<GroupGemStates> {
  return { active_skills: [], gems: [] };
}

function renderList(onSelect: (index: number | undefined) => void): HTMLElement {
  const { container } = withManifest(
    "poe1",
    SLOT_MANIFEST,
    <SocketGroupList
      build={threeGroupBuild()}
      game="poe1"
      buildRevision={1}
      selectedIndex={0}
      loadGemStates={emptyGemStates}
      onSelect={onSelect}
      onNewGroup={noopAsync}
      onDeleteGroup={noopAsync}
      onDeleteAll={noopAsync}
      onMoveGroup={noopAsync}
      onToggleGroup={noopBool}
      onSetMain={noopBool}
      onSetFullDps={noopBool}
    />,
  );
  return container;
}

function firstOption(): HTMLElement {
  const list = screen.getByRole("listbox", { name: "Socket Groups:" });
  const [first] = within(list).getAllByRole("option");
  if (first === undefined) {
    throw new Error("expected first option");
  }
  return first;
}

describe(SocketGroupList, () => {
  it("renders equipment-slot icons switching Weapon 1/2 to Bow/Quiver and omits icons for unslotted groups", () => {
    const container = renderList(vi.fn<(index: number | undefined) => void>());
    const rows = within(screen.getByRole("listbox", { name: "Socket Groups:" })).getAllByRole(
      "option",
    );
    expect(rows).toHaveLength(3);
    expect(imageSrcs(container, ".slot-silhouette-icon")).toStrictEqual([
      expect.stringContaining("icon_bow.png"),
      expect.stringContaining("icon_quiver.png"),
    ]);
  });

  it("navigates selection with ArrowDown, ArrowUp, Home, and End", () => {
    const onSelect = vi.fn<(index: number | undefined) => void>();
    renderList(onSelect);
    const first = firstOption();
    fireEvent.keyDown(first, { key: "ArrowDown" });
    fireEvent.keyDown(first, { key: "ArrowUp" });
    fireEvent.keyDown(first, { key: "End" });
    fireEvent.keyDown(first, { key: "Home" });
    expect(onSelect.mock.calls).toStrictEqual([[1], [2], [2], [0]]);
  });
});
