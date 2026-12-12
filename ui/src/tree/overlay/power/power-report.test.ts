import { FAR, NODE_BY_ID, REPORT_RESULT } from "./report-fixtures";
import { describe, expect, it } from "vitest";
import type { PowerReportView } from "./power-report";
import { powerReportRows } from "./power-report";

const UNALLOCATED: PowerReportView = {
  filter: "unallocated",
  showMasteries: true,
  sort: undefined,
};

function ids(view: Partial<PowerReportView>): readonly string[] {
  return powerReportRows(REPORT_RESULT, NODE_BY_ID, { ...UNALLOCATED, ...view }).map(
    (row) => row.key,
  );
}

describe(powerReportRows, () => {
  it("lists the unallocated nodes with a positive power, best first, without ascendancy nodes", () => {
    expect(ids({})).toStrictEqual(["1:", "2:", "5:51", "3:"]);
    expect(powerReportRows(undefined, NODE_BY_ID, UNALLOCATED)).toStrictEqual([]);
  });

  it("lists only the allocated nodes with the allocated filter", () => {
    expect(ids({ filter: "allocated" })).toStrictEqual(["4:"]);
  });

  it("leaves out the mastery effects without Show Masteries", () => {
    expect(ids({ showMasteries: false })).toStrictEqual(["1:", "2:", "3:"]);
  });

  it("sorts by each column as upstream does", () => {
    expect(ids({ sort: "type" })).toStrictEqual(["2:", "5:51", "3:", "1:"]);
    expect(ids({ sort: "power" })).toStrictEqual(["1:", "2:", "5:51", "3:"]);
    // A node without a path ("Anoint") comes last.
    expect(ids({ sort: "points" })).toStrictEqual(["2:", "5:51", "1:", "3:"]);
    // Equal powers per point fall back to the fewer points.
    expect(ids({ sort: "per_point" })).toStrictEqual(["2:", "5:51", "1:", "3:"]);
  });

  it("names a mastery row by its effect", () => {
    const [far, , mastery] = powerReportRows(REPORT_RESULT, NODE_BY_ID, UNALLOCATED);
    expect([far?.node, far?.type]).toStrictEqual([FAR, "Notable"]);
    expect([mastery?.name, mastery?.type]).toStrictEqual([
      "Life Mastery: +50 to maximum Life / 10% increased Life",
      "Mastery",
    ]);
  });
});
