// Test fixtures mirror Rust SpriteRect fields (`x`, `y`, `w`, `h`) and Option::None `null`.
/* oxlint-disable eslint/id-length, eslint/no-magic-numbers, unicorn/no-null */

import type { GameAssetManifest, GemOption, GemView, ItemView } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { imageSrcs, withManifest } from "./resolvers/test-helpers";
import { ClassPortrait } from "./ClassPortrait";
import { DollSlot } from "../../tabs/items/doll/DollSlot";
import { GemPicker } from "../../tabs/skills/picker/GemPicker";
import { GemRow } from "../../tabs/skills/gem-row/GemRow";
import { ItemList } from "../../tabs/items/ItemList";
import { parseMockItemCraftState } from "../../backend/mock-build/item-controls";

const POE1_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: { juggernaut: "ascendants/juggernaut.jpeg" },
  extra_images: [],
  game: "poe1",
  gem_backgrounds: {},
  gem_icons: {},
  tree_sprites: {},
  tree_version: "3_30",
  ui_icons: {
    icon_bow: "ui/icon_bow.png",
    icon_helmet: "ui/icon_helmet.png",
  },
  upstream_commit: "abc123",
};

const POE2_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: { stormweaver: "ascendants/stormweaver.png" },
  extra_images: [],
  game: "poe2",
  gem_backgrounds: {
    ArcPlayer: { h: 92, sheet: "gems/gem-backgrounds.png", w: 174, x: 0, y: 0 },
  },
  gem_icons: {
    "Art/2DArt/SkillIcons/SorceressArc.dds": {
      h: 64,
      sheet: "gems/gem-icons_64_64.png",
      w: 64,
      x: 128,
      y: 64,
    },
  },
  skill_icons: {
    ArcPlayer: "Art/2DArt/SkillIcons/SorceressArc.dds",
  },
  tree_sprites: {},
  tree_version: "0_5",
  ui_icons: { skillpanelskilliconframe: "ui/skillpanelskilliconframe.png" },
  upstream_commit: "def456",
};

const EMPTY_STYLE = {} as const;
const BOW_RAW = "Rarity: RARE\nDoom Wind\nThicket Bow";
const BOW_ITEM: ItemView = {
  active: true,
  craft_state: parseMockItemCraftState("poe1", BOW_RAW),
  id: 1,
  raw: BOW_RAW,
  slot: "Weapon 1",
  title: "Doom Wind",
};
const BOW_ITEMS: readonly ItemView[] = [BOW_ITEM];

const ARC_OPTION: GemOption = {
  can_imbue: false,
  color: "int",
  default_level: 20,
  gem_id: "GemArc",
  is_exceptional: false,
  is_support: false,
  level_requirement: 1,
  listing: "listed",
  name: "Arc",
  skill_id: "ArcPlayer",
  tags: ["Lightning", "Spell"],
};
const ARC_LIST = { error: "", items: [ARC_OPTION], status: "ready" } as const;
const ARC_GEM_VIEW: GemView = {
  corruption: null,
  count: 1,
  enabled: true,
  is_granted: false,
  is_support: false,
  level: 20,
  name_spec: "Arc",
  part_count: 0,
  quality: 0,
  skill_id: "ArcPlayer",
  skill_mine_count: null,
  skill_part: null,
  skill_stage_count: null,
  vaal_skills: [],
};

const POE2_RANKER = {
  buildRevision: 1,
  game: "poe2" as const,
  rank: vi.fn<() => Promise<never>>(),
  visibility: {
    characterLevel: 1,
    options: {
      default_gem_level: "normalMaximum" as const,
      default_gem_quality: 0,
      show_legacy_gems: false,
      show_support_gem_types: "ALL" as const,
      sort_gems_by_dps: false,
      sort_gems_by_dps_field: "CombinedDPS" as const,
    },
  },
};

describe("classPortrait and slot silhouette icons", () => {
  it("renders portrait frame when loaded and hides when manifest is absent", () => {
    const { container: withArt } = withManifest(
      "poe1",
      POE1_MANIFEST,
      <ClassPortrait ascendClassName="Juggernaut" className="Marauder" />,
    );
    expect(imageSrcs(withArt, ".header-portrait-img")).toStrictEqual([
      "pobrs-asset://localhost/poe1/ascendants/juggernaut.jpeg?v=abc123",
    ]);
    const { container: withoutArt } = render(
      <ClassPortrait ascendClassName="Juggernaut" className="Marauder" />,
    );
    expect(withoutArt.querySelector(".header-portrait-img")).toBeNull();
  });

  it("renders slot silhouette icons in ItemList and DollSlot without changing labels", () => {
    const onSelect = vi.fn<(slot: string) => void>();
    const onAction = vi.fn<(slot: string) => Promise<boolean>>().mockResolvedValue(true);
    const onPreview = vi.fn<(item: ItemView) => void>();
    const onPreviewEnd = vi.fn<() => void>();
    const { container } = withManifest(
      "poe1",
      POE1_MANIFEST,
      <>
        <ItemList
          game="poe1"
          items={BOW_ITEMS}
          selectedSlot={BOW_ITEM.slot}
          onSelect={onSelect}
          onToggleFlask={onAction}
          onUnequip={onAction}
        />
        <DollSlot
          slot="Helmet"
          item={undefined}
          selected={false}
          style={EMPTY_STYLE}
          onSelect={onSelect}
          onPreview={onPreview}
          onPreviewEnd={onPreviewEnd}
        />
      </>,
    );
    expect(imageSrcs(container, ".slot-silhouette-icon")).toStrictEqual([
      "pobrs-asset://localhost/poe1/ui/icon_bow.png?v=abc123",
      "pobrs-asset://localhost/poe1/ui/icon_helmet.png?v=abc123",
    ]);
    expect(screen.getByRole("button", { name: "Helmet: empty" })).toBeDefined();
  });
});

function labelOfGem(name: string): HTMLElement {
  const textNode = screen.getByText(name);
  return textNode.closest("label") ?? textNode;
}

describe("poE 2 gem icons and hover artwork", () => {
  it("renders PoE 2 gem sprite icon and toggles hover preview on GemRow mouse hover", () => {
    const ok = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    const { container } = withManifest(
      "poe2",
      POE2_MANIFEST,
      <ul>
        <GemRow
          game="poe2"
          gem={ARC_GEM_VIEW}
          groupIndex={0}
          gemIndex={0}
          onToggleGem={ok}
          onUpdateGem={ok}
          onSetGemSkillPart={ok}
          onRemoveGem={ok}
        />
      </ul>,
    );
    expect(container.querySelectorAll(".gem-art-tile")).toHaveLength(1);
    expect(container.querySelector(".gem-hover-preview")).toBeNull();
    const rowLabel = labelOfGem("Arc");
    fireEvent.mouseEnter(rowLabel);
    expect(container.querySelector(".gem-hover-preview")).not.toBeNull();
    fireEvent.mouseLeave(rowLabel);
    expect(container.querySelector(".gem-hover-preview")).toBeNull();
  });

  it("renders PoE 2 gem sprite icon and toggles hover preview on GemPicker", () => {
    const { container } = withManifest(
      "poe2",
      POE2_MANIFEST,
      <GemPicker
        groupIndex={0}
        groupTitle="Main"
        gems={ARC_LIST}
        ranker={POE2_RANKER}
        onPick={vi.fn<(gem: GemOption) => void>()}
        addingRanked={false}
        onAddRanked={vi.fn<() => void>()}
      />,
    );
    expect(container.querySelectorAll(".gem-art-tile")).toHaveLength(1);
    expect(container.querySelector(".gem-hover-preview")).toBeNull();
    fireEvent.mouseEnter(screen.getByRole("button", { name: /^Arc/u }));
    expect(container.querySelector(".gem-hover-preview")).not.toBeNull();
    fireEvent.mouseLeave(screen.getByRole("button", { name: /^Arc/u }));
    expect(container.querySelector(".gem-hover-preview")).toBeNull();
  });
});
