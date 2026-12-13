// Weapon sets, deltas, and IPC null payloads read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseAnointRankResult, parseNodePowerResult, parseTreeUrl } from "./node-power";
import { createIpcClient } from "../ipc";
import { demoBuild } from "../mock-demo";
import { parseTreeSpecDiff } from "./compare";

const COMMAND = "compute_node_power";
const REQUEST = {
  max_depth: 10,
  metric: { kind: "stat", stat: "Life" },
  weapon_set: 2,
} as const;
const ENTRY = {
  allocated: false,
  defence: null,
  mastery_effect: null,
  node_id: 7,
  per_point: 6.25,
  per_point_text: "6.3",
  points: 2,
  power: 12.5,
  power_text: "12.5",
};
const CLUSTER = {
  kind: "notable",
  name: "Fettle",
  node_id: 52_844,
  power: 206,
  power_text: "206",
  stats: ["+40 to maximum Life"],
};
const VALID = {
  clusters: [CLUSTER],
  entries: [ENTRY, { ...ENTRY, mastery_effect: 901, node_id: 9, points: null }],
  lower_is_better: false,
  request: REQUEST,
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("node power IPC", () => {
  it("calls compute_node_power with the request and reads the result", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValue(VALID);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    await expect(createIpcClient().computeNodePower(REQUEST)).resolves.toStrictEqual(VALID);
    expect(invoke.mock.calls).toStrictEqual([[COMMAND, { request: REQUEST }]]);
  });

  it("reads the Offence/Defence metric and every depth", () => {
    const request = { ...REQUEST, max_depth: null, metric: { kind: "offence_defence" } };
    expect(parseNodePowerResult({ ...VALID, request }, COMMAND).request).toStrictEqual(request);
  });

  it("rejects an unknown metric, weapon set, or a non-numeric power", () => {
    const metric = { ...REQUEST, metric: { kind: "mana" } };
    expect(() => parseNodePowerResult({ ...VALID, request: metric }, COMMAND)).toThrow(
      "power metric",
    );
    const set = { ...REQUEST, weapon_set: 4 };
    expect(() => parseNodePowerResult({ ...VALID, request: set }, COMMAND)).toThrow(
      "expected 'weapon_set' to be 0, 1, 2, or 3",
    );
    const badEntry = { ...VALID, entries: [{ ...ENTRY, power: "big" }] };
    expect(() => parseNodePowerResult(badEntry, COMMAND)).toThrow(
      "expected 'power' to be a finite number",
    );
  });

  it("rejects a cluster row of another node kind, and a result without cluster rows", () => {
    const mastery = { ...VALID, clusters: [{ ...CLUSTER, kind: "mastery" }] };
    expect(() => parseNodePowerResult(mastery, COMMAND)).toThrow(
      "expected 'clusters[0].kind' to be notable or keystone",
    );
    const { clusters: _clusters, ...withoutClusters } = VALID;
    expect(() => parseNodePowerResult(withoutClusters, COMMAND)).toThrow("clusters");
  });
});

describe("mock node power", () => {
  it("measures each node alone and its path, and allocated nodes by their removal", async () => {
    const mock = createIpcClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");

    const life = await mock.computeNodePower({ ...REQUEST, max_depth: null, weapon_set: 0 });

    // Nodes 1 to 4 are allocated, and each node gives 10 life. Keystone 6 is two points away.
    const byNode = new Map(life.entries.map((each) => [each.node_id, each]));
    expect([byNode.get(5)?.power, byNode.get(5)?.points]).toStrictEqual([10, 1]);
    expect([byNode.get(6)?.power, byNode.get(6)?.points, byNode.get(6)?.per_point]).toStrictEqual([
      10, 2, 10,
    ]);
    // Removing node 2 also removes nodes 3 and 4.
    expect([byNode.get(2)?.allocated, byNode.get(2)?.power, byNode.get(2)?.points]).toStrictEqual([
      true,
      -10,
      3,
    ]);
    const depth1 = await mock.computeNodePower({ ...REQUEST, max_depth: 1, weapon_set: 0 });
    expect(
      depth1.entries.filter((each) => !each.allocated).map((each) => each.node_id),
    ).toStrictEqual([5]);
  });

  it("measures the cluster notables at each depth in the mock backend", async () => {
    const mock = createIpcClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");

    const depth1 = await mock.computeNodePower({ ...REQUEST, max_depth: 1, weapon_set: 0 });
    const offence = await mock.computeNodePower({
      ...REQUEST,
      metric: { kind: "offence_defence" },
      weapon_set: 0,
    });

    expect(depth1.clusters.map((each) => [each.name, each.power])).toStrictEqual([
      ["Fettle", 10],
      ["Disciple of the Slaughter", 10],
    ]);
    expect(offence.clusters).toStrictEqual([]);
  });

  it("rejects a weapon set on PoE 1 in the mock backend", async () => {
    const mock = createIpcClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");
    await expect(mock.computeNodePower(REQUEST)).rejects.toThrow(
      "weapon set passive allocation is only supported for PoE 2",
    );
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
  changed_jewels: [],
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
