// Test fixtures use JSON null payloads and literal counts.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it } from "vitest";
import { parseTreeSpecRows, parseTreeSpecTooltip } from "./specs";
import { createMockClient } from "../../mock-backend";

const ROW = {
  ascendancy_name: "Juggernaut",
  class_name: "Marauder",
  id: 2,
  points_used: 1,
  title: "Default",
  version: "3.29",
  version_is_latest: false,
};

const DELTA = {
  after: 30,
  before: 40,
  delta: -10,
  improved: false,
  line: "-10 Strength",
  stat: "Str",
};

describe(parseTreeSpecTooltip, () => {
  it("reads the row, sockets, stat changes, and refund", () => {
    const refund = { ascendancy_nodes: 1, gold: 56, passive_nodes: 2 };
    const tooltip = { jewel_sockets: 1, row: ROW, switch: { deltas: [DELTA], refund } };
    expect(parseTreeSpecTooltip(tooltip, "get_tree_spec_tooltip")).toStrictEqual(tooltip);
    const active = { jewel_sockets: 0, row: ROW, switch: null };
    expect(parseTreeSpecTooltip(active, "get_tree_spec_tooltip")).toStrictEqual(active);
    const noRefund = { ...tooltip, switch: { deltas: [], refund: null } };
    expect(parseTreeSpecTooltip(noRefund, "get_tree_spec_tooltip")).toStrictEqual(noRefund);
  });

  it("rejects bad rows", () => {
    expect(parseTreeSpecRows([ROW], "list_tree_spec_rows")).toStrictEqual([ROW]);
    expect(() => parseTreeSpecRows({}, "list_tree_spec_rows")).toThrow("array of rows");
    expect(() =>
      parseTreeSpecRows([{ ...ROW, version_is_latest: "no" }], "list_tree_spec_rows"),
    ).toThrow("version_is_latest");
  });
});

describe("tree spec commands of the mock backend", () => {
  it("lists rows and shows the switch of another spec", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");
    const rows = await mock.listTreeSpecRows();
    expect(rows.map((row) => [row.id, row.points_used])).toStrictEqual([
      [1, 3],
      [2, 0],
    ]);
    const active = await mock.getTreeSpecTooltip(1);
    expect(active.switch).toBeNull();
    const other = await mock.getTreeSpecTooltip(2);
    expect(other.switch?.refund?.passive_nodes).toBe(3);
    await expect(mock.getTreeSpecTooltip(9)).rejects.toThrow("tree spec 9 not found");
  });

  it("previews one node without its path or dependent nodes", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>", "new");
    const removed = await mock.previewNodeAlone(2, 0);
    expect(removed.allocated).toBe(false);
    expect(removed.removed_nodes).toStrictEqual([]);
    const added = await mock.previewNodeAlone(5, 0);
    expect(added.allocated).toBe(true);
  });
});
