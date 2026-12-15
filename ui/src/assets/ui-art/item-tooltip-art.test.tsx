// Test fixtures mirror Rust SpriteRect fields (`x`, `y`, `w`, `h`) and Option::None `null`.
/* oxlint-disable eslint/id-length, eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it } from "vitest";
import { imageSrcs, withManifest } from "./resolvers/test-helpers";
import { render, screen } from "@testing-library/react";
import { AssetManifestProvider } from "./AssetManifestProvider";
import type { GameAssetManifest } from "../../backend/types";
import { ItemCard } from "../../tabs/items/card/ItemCard";
import { OilRecipeChips } from "./OilRecipeChips";
import { TreeTooltip } from "../../tree/overlay/tooltip/TreeTooltip";

const POE1_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: {},
  game: "poe1",
  gem_backgrounds: {},
  gem_icons: {},
  trees: {},
  ui_icons: {
    BlackOil: "ui/oils/BlackOil.png",
    CrimsonOil: "ui/oils/CrimsonOil.png",
    VioletOil: "ui/oils/VioletOil.png",
    eldericon: "ui/eldericon.png",
    itemsheaderrareleft: "ui/itemsheaderrareleft.png",
    itemsheaderraremiddle: "ui/itemsheaderraremiddle.png",
    itemsheaderrareright: "ui/itemsheaderrareright.png",
    itemsseparatorrare: "ui/itemsseparatorrare.png",
    notablepassiveheaderleft: "ui/notablepassiveheaderleft.png",
    notablepassiveheadermiddle: "ui/notablepassiveheadermiddle.png",
    notablepassiveheaderright: "ui/notablepassiveheaderright.png",
    shapericon: "ui/shapericon.png",
  },
  upstream_commit: "abc123",
};

const POE2_MANIFEST: GameAssetManifest = {
  ascendancy_portraits: {},
  game: "poe2",
  gem_backgrounds: {},
  gem_icons: {},
  trees: {
    "0_5": {
      connection_art: {},
      extra_images: [],
      images: {},
      sprites: {
        oils: {
          Guilt: { h: 108, sheet: "tree/oils_108_108.png", w: 108, x: 0, y: 0 },
          Ire: { h: 108, sheet: "tree/oils_108_108.png", w: 108, x: 108, y: 0 },
        },
      },
    },
  },
  ui_icons: {
    fractureditemsymbol: "ui/fractureditemsymbol.png",
    itemsseparatorrare: "ui/itemsseparatorrare.png",
    oraclenotablepassiveheaderleft: "ui/oraclenotablepassiveheaderleft.png",
    oraclenotablepassiveheadermiddle: "ui/oraclenotablepassiveheadermiddle.png",
    oraclenotablepassiveheaderright: "ui/oraclenotablepassiveheaderright.png",
    runicitemsheaderrareleft: "ui/runicitemsheaderrareleft.png",
    runicitemsheaderraremiddle: "ui/runicitemsheaderraremiddle.png",
    runicitemsheaderrareright: "ui/runicitemsheaderrareright.png",
    vaalitemicon: "ui/vaalitemicon.png",
    veileditemsymbol: "ui/veileditemsymbol.png",
  },
  upstream_commit: "def456",
};

const SHAPER_ELDER_ITEM = [
  "Rarity: RARE",
  "Doom Plate",
  "Astral Plate",
  "Shaper Item",
  "Elder Item",
  "Armour: 800",
  "Implicits: 1",
  "+12% to all Elemental Resistances",
  "+90 to maximum Life",
].join("\n");

const RUNIC_DESECRATED_MUTATED_POE2_ITEM = [
  "Rarity: RARE",
  "Runic Edge",
  "Runeforged Broad Greatsword",
  "Implicits: 0",
  "{desecrated}+100% increased Physical Damage",
  "{mutated}+30% to Fire Resistance",
  "Corrupted",
].join("\n");

const NOTABLE_HOVER = {
  node: {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id: 42,
    kind: "notable",
    mastery_effects: [],
    name: "Savagery",
    recipe: ["CrimsonOil", "BlackOil", "VioletOil"],
    stats: ["+1 to Maximum Frenzy Charges"],
    unsupported_lines: [],
    x: 0,
    y: 0,
  },
  point: { x: 20, y: 20 },
} as const;

const CONTAINER_SIZE = { height: 600, width: 800 } as const;
const ORACLE_NOTABLE_HOVER = {
  node: { ...NOTABLE_HOVER.node, recipe: undefined, unlock_ascendancy: "Oracle" },
  point: NOTABLE_HOVER.point,
} as const;
const POE2_RECIPE = ["Distilled Ire", "Distilled Guilt"] as const;

describe("itemCard visual art", () => {
  it("renders 3-slice rarity header, separators, and Shaper/Elder badges when manifest is loaded", () => {
    const { container } = withManifest("poe1", POE1_MANIFEST, <ItemCard raw={SHAPER_ELDER_ITEM} />);
    expect(screen.getByLabelText("Item card").className).toContain("item-card-art");
    expect(imageSrcs(container, ".poe-three-slice-badge")).toStrictEqual([
      "pobrs-asset://localhost/poe1/ui/shapericon.png?v=abc123",
      "pobrs-asset://localhost/poe1/ui/eldericon.png?v=abc123",
    ]);
    expect(imageSrcs(container, ".item-card-sep")[0]).toBe(
      "pobrs-asset://localhost/poe1/ui/itemsseparatorrare.png?v=abc123",
    );
  });

  it("renders PoE 2 runic header with Desecrated and Mutated icons from authentic item text", () => {
    const { container } = withManifest(
      "poe2",
      POE2_MANIFEST,
      <ItemCard raw={RUNIC_DESECRATED_MUTATED_POE2_ITEM} />,
    );
    expect(imageSrcs(container, ".poe-three-slice-left")).toStrictEqual([
      "pobrs-asset://localhost/poe2/ui/runicitemsheaderrareleft.png?v=def456",
    ]);
    expect(imageSrcs(container, ".poe-three-slice-badge")).toStrictEqual([
      "pobrs-asset://localhost/poe2/ui/veileditemsymbol.png?v=def456",
      "pobrs-asset://localhost/poe2/ui/vaalitemicon.png?v=def456",
    ]);
  });

  it("requires all three header slices before enabling item-card-art layout", () => {
    const partialManifest: GameAssetManifest = {
      ...POE1_MANIFEST,
      ui_icons: { itemsheaderrareleft: "ui/itemsheaderrareleft.png" },
    };
    const { container } = withManifest(
      "poe1",
      partialManifest,
      <ItemCard raw={SHAPER_ELDER_ITEM} />,
    );
    expect(screen.getByLabelText("Item card").className).not.toContain("item-card-art");
    expect(container.querySelector(".poe-three-slice")).toBeNull();
  });

  it("falls back cleanly to CSS header without manifest", () => {
    const { container } = render(<ItemCard raw={SHAPER_ELDER_ITEM} />);
    expect(container.querySelector(".poe-three-slice")).toBeNull();
    expect(container.querySelector(".item-card-sep")).toBeNull();
    expect(screen.getByText("Doom Plate")).toBeDefined();
  });
});

describe("treeTooltip and oil recipe UI art", () => {
  it("renders 3-slice passive header and PoE 1 oil recipe icons", () => {
    const { container } = withManifest(
      "poe1",
      POE1_MANIFEST,
      <TreeTooltip
        hover={NOTABLE_HOVER}
        containerSize={CONTAINER_SIZE}
        pathLength={0}
        preview={undefined}
      />,
    );
    expect(imageSrcs(container, ".poe-three-slice-left")[0]).toContain(
      "notablepassiveheaderleft.png?v=abc123",
    );
    const recipeEl = screen.getByLabelText("Anoint recipe");
    expect(recipeEl.textContent).toBe("Crimson • Black • Violet");
    expect(recipeEl.querySelectorAll("img.oil-recipe-icon")).toHaveLength(3);
  });

  it("renders PoE 2 Oracle passive tooltip header when the node has an Oracle unlock constraint", () => {
    const { container } = withManifest(
      "poe2",
      POE2_MANIFEST,
      <TreeTooltip
        hover={ORACLE_NOTABLE_HOVER}
        containerSize={CONTAINER_SIZE}
        pathLength={0}
        preview={undefined}
      />,
    );
    expect(imageSrcs(container, ".poe-three-slice-left")[0]).toContain(
      "oraclenotablepassiveheaderleft.png?v=def456",
    );
  });

  it("renders PoE 2 distilled emotion sprite icons of a 0.5 build while preserving the text", () => {
    const { container } = render(
      <AssetManifestProvider game="poe2" manifest={POE2_MANIFEST} treeVersion="0_5">
        <span aria-label="Anoint recipe">
          <OilRecipeChips recipe={POE2_RECIPE} />
        </span>
      </AssetManifestProvider>,
    );
    expect(screen.getByLabelText("Anoint recipe").textContent).toBe("Ire • Guilt");
    expect(container.querySelectorAll(".sprite-icon.oil-recipe-icon")).toHaveLength(2);
  });
});
