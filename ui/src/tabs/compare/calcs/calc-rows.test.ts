// Section ids, labels, and values read clearer as literals.
/* oxlint-disable unicorn/no-null */

import type { CalcRowView, CalcSectionView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { compareCalcSections } from "./calc-rows";
import { comparedCalcsEdit } from "./header/use-side-calcs";

const NO_DIFFERENCES: ReadonlySet<string> = new Set();

function row(label: string, value: string, id: string | null = null): CalcRowView {
  return { cells: [{ id, text: [{ color: null, text: value }] }], color: null, label };
}

function section(id: string, rows: readonly CalcRowView[], extra = ""): CalcSectionView {
  const header: CalcRowView = { cells: [], color: null, label: null };
  return {
    group: 1,
    id,
    sub_sections: [
      {
        collapsed: false,
        extra: [{ color: null, text: extra }],
        id: "Attack",
        label: "Attack",
        rows: [header, ...rows],
      },
    ],
    width: 1,
  };
}

function labels(sections: ReturnType<typeof compareCalcSections>): string[][] {
  return sections.map((each) =>
    each.subSections.flatMap((sub) => sub.rows.map(({ label }) => label)),
  );
}

describe("calcs comparison rows", () => {
  const primary = [section("Offence", [row("Damage", "10"), row("Speed", "1.5")])];
  const compared = [
    section("Offence", [row("Damage", "12"), row("Speed", "1.5"), row("Crit", "5%")]),
  ];

  it("keeps the rows that differ or that one build has, with only differences", () => {
    expect(labels(compareCalcSections(primary, compared, NO_DIFFERENCES))).toStrictEqual([
      ["Damage", "Crit"],
    ]);
    const values = compareCalcSections(primary, compared, NO_DIFFERENCES).flatMap(
      ({ subSections }) =>
        subSections.flatMap((sub) => sub.rows.map((each) => [each.primary, each.compared])),
    );
    expect(values).toStrictEqual([
      [[{ color: null, text: "10" }], [{ color: null, text: "12" }]],
      [undefined, [{ color: null, text: "5%" }]],
    ]);
  });

  it("keeps a row with the same value whose modifiers or breakdown differ", () => {
    const own = [section("Offence", [row("Speed", "1.5", "0.0.1.0")])];
    expect(labels(compareCalcSections(own, own, NO_DIFFERENCES))).toStrictEqual([]);
    const differing = new Set(["0.0.1.0"]);
    expect(labels(compareCalcSections(own, own, differing))).toStrictEqual([["Speed"]]);
  });

  it("keeps every row without the filter, in the order of the active build", () => {
    expect(labels(compareCalcSections(primary, compared))).toStrictEqual([
      ["Damage", "Speed", "Crit"],
    ]);
  });

  it("leaves out sections without differences, unless the summaries differ", () => {
    const same = [section("Offence", [row("Damage", "10")], "100")];
    expect(compareCalcSections(same, same, NO_DIFFERENCES)).toStrictEqual([]);
    const otherExtra = [section("Offence", [row("Damage", "10")], "200")];
    expect(labels(compareCalcSections(same, otherExtra, NO_DIFFERENCES))).toStrictEqual([[]]);
  });

  it("shows only the sections of the active build, as upstream", () => {
    const extra = [...compared, section("Defence", [row("Life", "50")])];
    expect(compareCalcSections(primary, extra).map(({ id }) => id)).toStrictEqual(["Offence"]);
  });

  it("sends a Calcs choice of the compared build as its edit", () => {
    expect(comparedCalcsEdit({ activeSkill: 2, choices: {}, groupIndex: 1 })).toStrictEqual({
      active_skill: 2,
      choices: {},
      group_index: 1,
      kind: "calcs_skill",
    });
    expect(comparedCalcsEdit({ choices: { skill_part: 3 }, groupIndex: 0 })).toStrictEqual({
      active_skill: null,
      choices: { skill_part: 3 },
      group_index: 0,
      kind: "calcs_skill",
    });
  });
});
