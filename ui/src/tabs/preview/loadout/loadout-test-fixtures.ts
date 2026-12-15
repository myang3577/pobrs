// Test fixtures mirror BuildView payloads from Rust, including null for Option::None.
/* oxlint-disable unicorn/no-null */

import type {
  BuildItemView,
  BuildView,
  Game,
  GemColor,
  GemView,
  ItemView,
  SkillGroupView,
} from "../../../backend/types";
import { demoBuild } from "../../../backend/mock-demo";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";

const FIRST_INDEX = 0;
const LEVEL_ONE = 1;
const LEVEL_TWENTY = 20;
const QUALITY_TWENTY = 20;
const QUALITY_ZERO = 0;

function resolveNumber(value: number | null | undefined, fallback: number): number | null {
  if (value === undefined) {
    return fallback;
  }
  return value;
}

function makeItem(
  game: Game,
  spec: {
    readonly active?: boolean;
    readonly id: number;
    readonly mod?: string;
    readonly rarity: "MAGIC" | "NORMAL" | "RARE" | "UNIQUE";
    readonly slot: string;
    readonly title: string;
  },
): ItemView {
  const modLine = spec.mod ?? "+20 to maximum Life";
  const raw = `Rarity: ${spec.rarity}\n${spec.title}\n${modLine}`;
  return {
    active: spec.active ?? true,
    craft_state: parseMockItemCraftState(game, raw),
    id: spec.id,
    raw,
    slot: spec.slot,
    title: spec.title,
  };
}

/** The pool entry of the equipped `item`. Its name is the single name line of the fixture. */
function poolEntry(template: BuildItemView, item: ItemView): BuildItemView {
  return {
    ...template,
    craft_state: item.craft_state,
    equipped_slot: item.slot,
    id: item.id,
    name: item.title,
    raw: item.raw,
    title: item.title,
  };
}

/** A pool item of the demo build, to copy for new pool items. */
function poolTemplate(game: Game): BuildItemView {
  const [template] = demoBuild(game, true).all_items;
  if (template === undefined) {
    throw new Error("expected a demo pool item");
  }
  return template;
}

/** The demo build with `overrides`. The item pool holds the equipped `items` like the backend. */
function makeBuild(game: Game, overrides: Partial<BuildView> = {}): BuildView {
  const base = demoBuild(game, true);
  if (overrides.items === undefined) {
    return { ...base, ...overrides };
  }
  const template = poolTemplate(game);
  const equipped = overrides.items.map((item) => poolEntry(template, item));
  const equippedIds = new Set(equipped.map((item) => item.id));
  const unequipped = base.all_items.filter((item) => !equippedIds.has(item.id));
  return { ...base, all_items: [...equipped, ...unequipped], ...overrides };
}

function makeRarityBuild(): BuildView {
  return makeBuild("poe1", {
    items: [
      makeItem("poe1", { id: 1, rarity: "NORMAL", slot: "Weapon 1", title: "Rusted Sword" }),
      makeItem("poe1", { id: 2, rarity: "MAGIC", slot: "Helmet", title: "Sturdy Helm" }),
      makeItem("poe1", {
        id: 3,
        mod: "+88 to maximum Life",
        rarity: "RARE",
        slot: "Body Armour",
        title: "Eagle Coat",
      }),
      makeItem("poe1", { id: 4, rarity: "UNIQUE", slot: "Belt", title: "Mageblood" }),
    ],
  });
}

function makeGem(spec: {
  readonly color?: GemColor | undefined;
  readonly enabled?: boolean;
  readonly isGranted?: boolean;
  readonly isSupport?: boolean;
  readonly level?: number | null;
  readonly name: string;
  readonly quality?: number | null;
  readonly skillId?: string | null;
}): GemView {
  return {
    color: spec.color,
    corruption: null,
    count: 1,
    enabled: spec.enabled ?? true,
    err_msg: null,
    is_granted: spec.isGranted ?? false,
    is_support: spec.isSupport ?? false,
    level: resolveNumber(spec.level, LEVEL_TWENTY),
    name_spec: spec.name,
    quality: resolveNumber(spec.quality, QUALITY_ZERO),
    skill_id: spec.skillId ?? null,
    vaal_skills: [],
  };
}

function makeGroup(base: SkillGroupView, overrides: Partial<SkillGroupView>): SkillGroupView {
  return {
    ...base,
    ...overrides,
  };
}

function demoBaseGroup(build: BuildView): SkillGroupView {
  const [first] = build.skills;
  if (first === undefined) {
    throw new Error("expected demo build to have a skill group");
  }
  return first;
}

function makeExplodeGem(): GemView {
  return makeGem({
    isGranted: true,
    level: LEVEL_ONE,
    name: "",
    quality: QUALITY_ZERO,
    skillId: "EnemyExplode",
  });
}

function makeExplodeGroup(
  template: SkillGroupView,
  overrides: Partial<SkillGroupView> = {},
): SkillGroupView {
  return makeGroup(template, {
    active_skill_gems: [FIRST_INDEX],
    active_skills: ["Enemy Explode"],
    gems: [makeExplodeGem()],
    label: "On Kill Monster Explosion",
    slot: null,
    source: "Explode",
    ...overrides,
  });
}

function makeMixedGemBuild(): BuildView {
  const base = demoBuild("poe1", true);
  const template = demoBaseGroup(base);
  return {
    ...base,
    main_socket_group: 1,
    skills: [
      makeGroup(template, {
        enabled: true,
        gems: [
          makeGem({
            color: "dex",
            enabled: false,
            isSupport: true,
            name: "Hypothermia",
            quality: QUALITY_TWENTY,
          }),
          makeGem({ color: "str", name: "Cleave", quality: QUALITY_TWENTY }),
          makeGem({ color: "int", isSupport: true, name: "Arcane Surge" }),
          makeGem({ color: undefined, isSupport: true, name: "Empower" }),
        ],
        label: "Main",
        slot: "Weapon 1",
      }),
      makeGroup(template, {
        enabled: false,
        gems: [makeGem({ color: "str", name: "Determination" })],
        label: "Auras",
        slot: "Helmet",
      }),
      makeGroup(template, {
        enabled: true,
        gems: [makeGem({ color: "int", isGranted: true, name: "Aspect of the Spider" })],
        granted_by: { name: "Fenumus' Shroud" },
        label: null,
        slot: "Body Armour",
        source: "Item:9:Fenumus' Shroud",
      }),
    ],
  };
}

export {
  demoBaseGroup,
  makeBuild,
  makeExplodeGem,
  makeExplodeGroup,
  makeGem,
  makeGroup,
  makeItem,
  makeMixedGemBuild,
  makeRarityBuild,
  poolTemplate,
};
