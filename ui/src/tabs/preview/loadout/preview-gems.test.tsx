// Test fixtures mirror BuildView payloads from Rust, including null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, GemColor, GemView, SkillGroupView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { render, screen, within } from "@testing-library/react";
import type { PreviewGemGroup } from "./preview-gems";
import { PreviewGems } from "./PreviewGems";
import { buildPreviewGemGroups } from "./preview-gems";
import { demoBuild } from "../../../backend/mock-demo";

const EMPTY_GROUPS: readonly PreviewGemGroup[] = [];
const LEVEL_TWENTY = 20;
const QUALITY_TWENTY = 20;
const QUALITY_ZERO = 0;
const SECOND_GROUP = 2;

function resolveNumber(value: number | null | undefined, fallback: number): number | null {
  if (value === undefined) {
    return fallback;
  }
  return value;
}

function makeGem(spec: {
  readonly color?: GemColor | undefined;
  readonly enabled?: boolean;
  readonly isGranted?: boolean;
  readonly isSupport?: boolean;
  readonly level?: number | null;
  readonly name: string;
  readonly quality?: number | null;
}): GemView {
  return {
    color: spec.color,
    corruption: null,
    count: 1,
    enabled: spec.enabled ?? true,
    is_granted: spec.isGranted ?? false,
    is_support: spec.isSupport ?? false,
    level: resolveNumber(spec.level, LEVEL_TWENTY),
    name_spec: spec.name,
    part_count: 0,
    quality: resolveNumber(spec.quality, QUALITY_ZERO),
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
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

function makeMixedBuild(): BuildView {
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

    const [, mainGroup, grantedGroup] = buildPreviewGemGroups(build);
    const groups = buildPreviewGemGroups(build);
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
});

describe(PreviewGems, () => {
  it("marks the main socket group and orders active gems before supports", () => {
    render(<PreviewGems groups={buildPreviewGemGroups(makeMixedBuild())} />);
    const mainGroup = screen.getByRole("article", { name: "Main" });

    expect(mainGroup.dataset["main"]).toBe("true");
    expect(within(mainGroup).getByText("Main", { selector: ".skill-main-badge" })).toBeInstanceOf(
      HTMLElement,
    );
    expect(
      within(mainGroup)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual(["Cleave20/20", "Hypothermia20/20", "Arcane Surge20/0", "Empower20/0"]);
  });

  it("applies gem attribute color classes", () => {
    render(<PreviewGems groups={buildPreviewGemGroups(makeMixedBuild())} />);
    const mainGroup = screen.getByRole("article", { name: "Main" });

    expect(within(mainGroup).getByText("Cleave").className).toContain("gem-color-str");
    expect(within(mainGroup).getByText("Hypothermia").className).toContain("gem-color-dex");
    expect(within(mainGroup).getByText("Arcane Surge").className).toContain("gem-color-int");
    expect(within(mainGroup).getByText("Empower").className).toContain("gem-color-none");
  });

  it("dims disabled groups and disabled gems, and labels granted groups", () => {
    render(<PreviewGems groups={buildPreviewGemGroups(makeMixedBuild())} />);
    const mainGroup = screen.getByRole("article", { name: "Main" });
    const [, disabledGemRow] = within(mainGroup).getAllByRole("listitem");
    const disabledGroup = screen.getByRole("article", { name: "Auras" });
    const grantedGroup = screen.getByRole("article", { name: "Body Armour" });

    expect(disabledGemRow?.dataset["disabled"]).toBe("true");
    expect(disabledGemRow?.className).toContain("preview-gem-disabled");
    expect(disabledGroup.dataset["disabled"]).toBe("true");
    expect(disabledGroup.className).toContain("preview-gem-group-disabled");
    expect(within(grantedGroup).getByText("Source: Fenumus' Shroud")).toBeInstanceOf(HTMLElement);
  });

  it("shows an empty state when there are no skill groups", () => {
    render(<PreviewGems groups={EMPTY_GROUPS} />);
    expect(screen.getByText("No skill groups.")).toBeInstanceOf(HTMLElement);
  });
});
