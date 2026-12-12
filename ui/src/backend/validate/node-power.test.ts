// Weapon sets, deltas, and IPC null payloads read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { demoBuild, demoTree } from "../mock-demo";
import { parseAnointRankResult, parseNodePowerResult, parseTreeUrl } from "./node-power";
import { createIpcClient } from "../ipc";
import { mockNodePower } from "../mock-build/passive";
import { parseTreeSpecDiff } from "./compare";

const COMMAND = "compute_node_power";
const VALID = {
  baseline_value: 250,
  entries: [
    { delta: 12.5, node_id: 7, points: 2 },
    { delta: -3, node_id: 9, points: 1 },
  ],
  max_abs_delta: 12.5,
  stat: "life",
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("node power IPC", () => {
  it("calls compute_node_power with camelCase arguments and reads the result", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValue(VALID);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    await expect(createIpcClient().computeNodePower("life", 2)).resolves.toStrictEqual(VALID);
    expect(invoke.mock.calls).toStrictEqual([[COMMAND, { stat: "life", weaponSet: 2 }]]);
  });

  it("reads the combined and full DPS stats", () => {
    for (const stat of ["combined_dps", "full_dps"]) {
      expect(parseNodePowerResult({ ...VALID, stat }, COMMAND).stat).toBe(stat);
    }
  });

  it("rejects a missing or non-finite baseline", () => {
    const missing: Record<string, unknown> = { ...VALID };
    Reflect.deleteProperty(missing, "baseline_value");
    expect(() => parseNodePowerResult(missing, COMMAND)).toThrow("baseline_value");
    expect(() =>
      parseNodePowerResult({ ...VALID, baseline_value: Number.POSITIVE_INFINITY }, COMMAND),
    ).toThrow("expected 'baseline_value' to be a finite number");
  });

  it("rejects unknown stats and non-numeric deltas", () => {
    expect(() => parseNodePowerResult({ ...VALID, stat: "mana" }, COMMAND)).toThrow(
      "expected 'stat' to be a power stat",
    );
    const badEntry = { ...VALID, entries: [{ delta: "big", node_id: 7, points: 2 }] };
    expect(() => parseNodePowerResult(badEntry, COMMAND)).toThrow(
      "expected 'delta' to be a finite number",
    );
  });
});

describe("mock node power", () => {
  it("falls back to total DPS for combined DPS in the mock backend", () => {
    const tree = demoTree("poe1");
    const build = { ...demoBuild("poe1", true), stats: { TotalDPS: 1000 } };
    const context = {
      evaluate: (path: readonly number[]) => ({ TotalDPS: 1000 + 10 * path.length }),
      tree,
      weaponSet: 0,
    } as const;
    const combined = mockNodePower(build, "combined_dps", context);

    expect(combined.baseline_value).toBe(1000);
    expect(combined).toStrictEqual({
      ...mockNodePower(build, "dps", context),
      stat: "combined_dps",
    });
    expect(mockNodePower(build, "full_dps", context).baseline_value).toBe(0);
  });
});

const VALID_ANOINT_RANK = {
  baseline_value: 4000,
  current_anoint: "Beef",
  entries: [
    {
      delta: 120,
      name: "Savagery",
      node_id: 101,
      recipe: ["CrimsonOil", "BlackOil", "VioletOil"],
      relative_delta: 0.03,
      stats: ["+1 to Maximum Frenzy Charges"],
    },
  ],
  stat: "combined_dps",
  used_recipe_filter: true,
};

const VALID_SPEC_DIFF = {
  added_masteries: [[9, 901]],
  added_nodes: [5, 6],
  ascendancy_changed: false,
  changed_masteries: [{ from_effect: 901, node_id: 9, to_effect: 902 }],
  changed_overrides: [],
  class_changed: false,
  removed_masteries: [],
  removed_nodes: [3],
  shared_node_count: 2,
  weapon_set_diffs: [{ added_nodes: [5], removed_nodes: [], set_number: 1 }],
};

describe("anoint ranking, tree URL, and spec compare IPC", () => {
  it("calls rank_anoints, export_active_tree_url, import_tree_url, and compare_tree_specs", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    const build = demoBuild("poe1", true);
    invoke
      .mockResolvedValueOnce(VALID_ANOINT_RANK)
      .mockResolvedValueOnce("https://www.pathofexile.com/passive-skill-tree/abc")
      .mockResolvedValueOnce(build)
      .mockResolvedValueOnce(VALID_SPEC_DIFF);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    await expect(
      client.rankAnoints({ anoint: 0, query: "savage", stat: "combined_dps" }),
    ).resolves.toStrictEqual(VALID_ANOINT_RANK);
    await expect(client.exportActiveTreeUrl()).resolves.toBe(
      "https://www.pathofexile.com/passive-skill-tree/abc",
    );
    await expect(
      client.importTreeUrl("https://www.pathofexile.com/passive-skill-tree/abc", "Plan"),
    ).resolves.toStrictEqual(build);
    await expect(client.compareTreeSpecs(1, 2)).resolves.toStrictEqual(VALID_SPEC_DIFF);

    expect(invoke.mock.calls).toStrictEqual([
      ["rank_anoints", { anoint: 0, query: "savage", stat: "combined_dps" }],
      ["export_active_tree_url"],
      [
        "import_tree_url",
        { title: "Plan", url: "https://www.pathofexile.com/passive-skill-tree/abc" },
      ],
      ["compare_tree_specs", { baseSpecIndex: 1, targetSpecIndex: 2 }],
    ]);
  });

  it("rejects malformed anoint ranking, spec diff, and tree URL responses", () => {
    expect(() =>
      parseAnointRankResult({ ...VALID_ANOINT_RANK, stat: "invalid" }, "rank_anoints"),
    ).toThrow("power stat");
    expect(() => parseTreeUrl(123, "export_active_tree_url")).toThrow("tree URL string");
    expect(() =>
      parseTreeSpecDiff({ ...VALID_SPEC_DIFF, added_masteries: [[1]] }, "compare_tree_specs"),
    ).toThrow("[node, effect] pair");
  });

  it("ranks anoints and diffs specs in the mock backend", async () => {
    const mock = createIpcClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");

    const ranked = await mock.rankAnoints({ anoint: 0, query: "crimson", stat: "combined_dps" });
    expect(ranked.entries.map((entry) => entry.name)).toContain("Savagery");

    const diff = await mock.compareTreeSpecs(1, 2);
    expect(diff.removed_nodes).toStrictEqual([2, 3, 4]);
    expect(diff.shared_node_count).toBe(1);
  });

  it("round-trips passive tree URLs in the mock backend", async () => {
    const mock = createIpcClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");

    const url = await mock.exportActiveTreeUrl();
    expect(url).toContain("pathofexile.com/passive-skill-tree/");
    await mock.togglePassiveNode(4, 0);
    const imported = await mock.importTreeUrl(url, "Plan");
    expect(imported.allocated_nodes).toStrictEqual([1, 2, 3, 4]);
    await expect(mock.importTreeUrl("not a url", "Plan")).rejects.toThrow(
      "invalid passive skill tree URL",
    );
  });
});
