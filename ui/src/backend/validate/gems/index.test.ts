// Deltas, levels, and indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseGemRankingResult, parseGemTooltip } from ".";
import type { BuildView } from "../../types";
import { POE1_XML } from "../../../testing/test-support";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";
import { parseBuildView } from "../build-view";

const COMMAND = "rank_gems";
const ENTRY = {
  color: "int",
  delta: 142_300,
  gem_id: "Metadata/Items/Gems/SupportGemControlledDestruction",
  is_support: true,
  level: 20,
  listing: "listed",
  name: "Controlled Destruction Support",
  quality: 0,
  relative_delta: 0.25,
  skill_id: "SupportControlledDestruction",
  tags: ["spell", "support"],
};
const RANKING = { baseline_value: 569_200, entries: [ENTRY], group_index: 1, stat: "combined_dps" };

function withEntry(patch: Readonly<Record<string, unknown>>): Readonly<Record<string, unknown>> {
  return { ...RANKING, entries: [{ ...ENTRY, ...patch }] };
}

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("gem ranking IPC", () => {
  it("sends camelCase arguments with null overrides and reads the ranking", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValue(RANKING);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    const input = { groupIndex: 1, level: null, quality: 20, stat: "combined_dps" } as const;
    await expect(client.rankGems(input)).resolves.toStrictEqual(RANKING);
    expect(invoke).toHaveBeenCalledExactlyOnceWith(COMMAND, {
      groupIndex: 1,
      level: null,
      quality: 20,
      stat: "combined_dps",
    });
  });

  it.each([
    [{ ...RANKING, stat: "life" }, "expected 'stat' to be a gem rank stat"],
    [{ ...RANKING, baseline_value: Number.NaN }, "expected 'baseline_value' to be a finite number"],
    [{ ...RANKING, group_index: -1 }, "expected 'group_index' to be a non-negative integer"],
    [withEntry({ delta: Infinity }), "expected 'delta' to be a finite number"],
    [withEntry({ relative_delta: "big" }), "expected 'relative_delta' to be a finite number"],
    [withEntry({ level: 20.5 }), "expected 'level' to be a non-negative integer"],
    [withEntry({ quality: -1 }), "expected 'quality' to be a non-negative integer"],
    [withEntry({ color: "red" }), "expected 'color' to be str, dex, int, or none"],
  ])("rejects an invalid response %#", (payload, message) => {
    expect(() => parseGemRankingResult(payload, COMMAND)).toThrow(message);
  });
});

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

/** A valid build view payload from the mock backend. */
async function mockView(): Promise<BuildView> {
  const mock = createMockClient();
  await mock.loadGameData("poe1", "/data");
  await mock.importBuild(POE1_XML, "new");
  const view = await mock.getBuildView();
  if (view === undefined) {
    throw new Error("no build");
  }
  return view;
}

function installInvoke(response: unknown): ReturnType<typeof vi.fn<Invoke>> {
  const invoke = vi.fn<Invoke>().mockResolvedValue(response);
  Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
  return invoke;
}

const TOOLTIP = {
  color: "int",
  effects: [
    {
      attack_damage_percent: null,
      attack_speed_percent: null,
      attack_time_secs: null,
      cast_time_secs: 0.75,
      cooldown_secs: null,
      cost_multiplier: null,
      costs: [{ amount: 12, resource: "Mana" }],
      crit_chance: 6,
      damage_effectiveness_percent: 240,
      is_support: false,
      name: "Arc",
      quality_stats: [{ stat: "chain_count", value: 1 }],
      reservations: [],
      skill_id: "ArcPlayer",
      stat_sets: [{ label: null, stats: [{ stat: "base_chance_to_shock_%", value: 10 }] }],
      stored_uses: null,
    },
  ],
  gem_id: null,
  is_support: false,
  level: 20,
  max_level: 20,
  name: "Arc",
  quality: 20,
  requirements: { dex: 0, int: 155, level: 70, str: 0 },
  skill_id: "ArcPlayer",
  state: null,
  tags: ["lightning", "spell"],
};

describe("gem tooltip IPC", () => {
  it("sends the camelCase request of get_gem_tooltip and reads the tooltip", async () => {
    const invoke = installInvoke(TOOLTIP);
    const request = {
      game: "poe2",
      gemId: null,
      level: 20,
      nameSpec: "Arc",
      quality: 20,
      skillId: "ArcPlayer",
      socket: null,
    } as const;
    await expect(createIpcClient().getGemTooltip(request)).resolves.toStrictEqual(TOOLTIP);
    expect(invoke).toHaveBeenCalledExactlyOnceWith("get_gem_tooltip", { request });
  });

  it.each([
    [{ ...TOOLTIP, color: "red" }, "expected 'color' to be str, dex, int, or none"],
    [{ ...TOOLTIP, requirements: null }, "expected requirements to be an object"],
    [{ ...TOOLTIP, effects: [{ ...TOOLTIP.effects[0], costs: [{}] }] }, "expected 'amount'"],
    [{ ...TOOLTIP, level: -1 }, "expected 'level' to be a non-negative integer"],
  ])("rejects an invalid tooltip %#", (payload, message) => {
    expect(() => parseGemTooltip(payload, "get_gem_tooltip")).toThrow(message);
  });
});

describe("skill group order and tree reset IPC", () => {
  it("sends the command names and argument names of the Rust commands", async () => {
    const invoke = installInvoke(await mockView());
    const client = createIpcClient();
    const paste = {
      enabled: true,
      gems: [],
      include_in_full_dps: false,
      weapon_sets: { set1: true, set2: true, set3: true },
    } as const;
    await client.moveSkillGroup(0, 2);
    await client.duplicateSkillGroup(1);
    await client.pasteSkillGroup(paste);
    await client.resetTree();
    expect(invoke.mock.calls).toStrictEqual([
      ["move_skill_group", { fromIndex: 0, toIndex: 2 }],
      ["duplicate_skill_group", { groupIndex: 1 }],
      ["paste_skill_group", { paste }],
      ["reset_tree", {}],
    ]);
  });
});

describe("build view gem colors and point budgets", () => {
  it("reads the gem color and defaults absent budgets", async () => {
    const view = await mockView();
    const progress = {
      act: 7,
      extra_points: 1,
      labyrinth: "Normal Lab",
      quest_points: 12,
      required_level: 50,
    };
    const counts = { ascendancy: 1, gold_per_point: 3400, points: 7, progress, total: 9 };
    const legacy = { ...view, allocation_counts: counts };
    const parsed = parseBuildView(legacy, "get_build_view");
    expect(parsed.skills[0]?.gems[0]?.color).toBe("str");
    expect(parsed.allocation_counts).toStrictEqual({
      ascendancy: 1,
      budget_points: 7,
      gold_per_point: 3400,
      max_ascendancy: 0,
      max_points: 0,
      points: 7,
      progress,
      total: 9,
    });
    const badLab = { ...counts, progress: { ...progress, labyrinth: "Eternal Lab" } };
    expect(() => parseBuildView({ ...view, allocation_counts: badLab }, "get_build_view")).toThrow(
      "unknown labyrinth 'Eternal Lab'",
    );
  });

  it("reads the PoE 2 weapon set budgets and rejects a bad gem color", async () => {
    const view = await mockView();
    const weaponSets = { count: 3, max: 24, used: [3, 1, 2] };
    const counts = { ...view.allocation_counts, weapon_sets: weaponSets };
    const parsed = parseBuildView({ ...view, allocation_counts: counts }, "get_build_view");
    expect(parsed.allocation_counts.weapon_sets).toStrictEqual(weaponSets);
    const [group] = view.skills;
    const badGem = { ...group?.gems[0], color: "red" };
    const bad = { ...view, skills: [{ ...group, gems: [badGem] }] };
    expect(() => parseBuildView(bad, "get_build_view")).toThrow("expected 'color'");
  });
});
