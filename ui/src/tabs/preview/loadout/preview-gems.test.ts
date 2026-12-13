// Test fixtures mirror BuildView payloads from Rust, including null for Option::None.
/* oxlint-disable unicorn/no-null */

import {
  demoBaseGroup,
  makeExplodeGem,
  makeExplodeGroup,
  makeGem,
  makeGroup,
  makeMixedGemBuild,
} from "./loadout-test-fixtures";
import { describe, expect, it } from "vitest";
import type { BuildView } from "../../../backend/types";
import { buildPreviewGemGroups } from "./preview-gems";
import { demoBuild } from "../../../backend/mock-demo";

const OUT_OF_RANGE_HIGH = 99;
const OUT_OF_RANGE_LOW = 0;
const QUALITY_TWENTY = 20;
const SECOND_GEM_INDEX = 1;
const SECOND_GROUP = 2;

describe(buildPreviewGemGroups, () => {
  it("keeps group build order, orders active gems before supports, and resolves titles", () => {
    const base = demoBuild("poe1", true);
    const template = demoBaseGroup(base);
    const build: BuildView = {
      ...base,
      main_socket_group: SECOND_GROUP,
      skills: [
        makeGroup(template, {
          gems: [
            makeGem({ color: "dex", isSupport: true, name: "Faster Attacks" }),
            makeGem({ color: "str", name: "Leap Slam", quality: QUALITY_TWENTY }),
          ],
          label: null,
          slot: "Boots",
        }),
        makeGroup(template, {
          gems: [
            makeGem({ color: "str", isSupport: true, name: "Brutality", quality: QUALITY_TWENTY }),
            makeGem({ color: "str", name: "Cleave", quality: QUALITY_TWENTY }),
            makeGem({ color: "int", isSupport: true, name: "Concentrated Effect" }),
            makeGem({ color: "dex", name: "Vaal Cleave", quality: null }),
          ],
          label: "Main Attack",
          slot: "Body Armour",
        }),
        makeGroup(template, {
          gems: [makeGem({ color: "int", isGranted: true, name: "Whispering Ice" })],
          granted_by: { name: "The Whispering Ice" },
          label: null,
          slot: "Weapon 1",
          source: "Item:5:The Whispering Ice",
        }),
      ],
    };

    const groups = buildPreviewGemGroups(build);
    const [, mainGroup, grantedGroup] = groups;
    expect(groups.map((group) => group.title)).toStrictEqual(["Boots", "Main Attack", "Weapon 1"]);
    expect(groups.map((group) => group.isMain)).toStrictEqual([false, true, false]);
    expect(mainGroup?.slotBadge).toBe("Body Armour");
    expect(mainGroup?.gems.map((gem) => `${gem.name}:${String(gem.levelQuality)}`)).toStrictEqual([
      "Cleave:20/20",
      "Vaal Cleave:20",
      "Brutality:20/20",
      "Concentrated Effect:20/0",
    ]);
    expect(grantedGroup?.source).toBe("The Whispering Ice");
  });

  it("clamps out-of-range main_socket_group values to the first or last group", () => {
    const base = makeMixedGemBuild();

    const low = buildPreviewGemGroups({ ...base, main_socket_group: OUT_OF_RANGE_LOW });
    expect(low.map((group) => group.isMain)).toStrictEqual([true, false, false]);

    const high = buildPreviewGemGroups({ ...base, main_socket_group: OUT_OF_RANGE_HIGH });
    expect(high.map((group) => group.isMain)).toStrictEqual([false, false, true]);

    expect(buildPreviewGemGroups({ ...base, main_socket_group: 1, skills: [] })).toStrictEqual([]);
  });

  it("resolves synthetic Explode gem names from active_skills after active/support reordering", () => {
    const base = demoBuild("poe1", true);
    const template = demoBaseGroup(base);
    const build: BuildView = {
      ...base,
      skills: [
        makeExplodeGroup(template, {
          active_skill_gems: [SECOND_GEM_INDEX],
          gems: [
            makeGem({ color: "int", isSupport: true, name: "Increased Area of Effect" }),
            makeExplodeGem(),
          ],
        }),
      ],
    };

    const [explodeGroup] = buildPreviewGemGroups(build);
    expect(explodeGroup?.title).toBe("On Kill Monster Explosion");
    expect(explodeGroup?.source).toBe("Explode");
    expect(explodeGroup?.gems.map((gem) => gem.name)).toStrictEqual([
      "Enemy Explode",
      "Increased Area of Effect",
    ]);
  });

  it("falls back to active_skills or skill_id for unlabeled nameSpec-less groups", () => {
    const base = demoBuild("poe1", true);
    const template = demoBaseGroup(base);
    const build: BuildView = {
      ...base,
      skills: [
        makeExplodeGroup(template, { label: null }),
        makeExplodeGroup(template, {
          active_skill_gems: [],
          active_skills: [],
          label: null,
          source: null,
        }),
      ],
    };

    const [activeResolved, skillIdFallback] = buildPreviewGemGroups(build);
    expect(activeResolved?.title).toBe("Enemy Explode");
    expect(activeResolved?.gems.map((gem) => gem.name)).toStrictEqual(["Enemy Explode"]);
    expect(skillIdFallback?.title).toBe("EnemyExplode");
    expect(skillIdFallback?.gems.map((gem) => gem.name)).toStrictEqual(["EnemyExplode"]);
  });
});
