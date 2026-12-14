// Fixtures mirror the Rust payloads, including null for Option::None.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { afterEach, describe, expect, it, vi } from "vitest";
import { parseCalcsInspectView, parseOptionalStatBreakdown } from "./breakdown";
import { createIpcClient } from "../../ipc";
import { demoBuild } from "../../mock-demo";
import { parseBuildView } from "../build-view";

const BREAKDOWN = {
  base_total: 0,
  entries: [],
  final_value: 40_000,
  inc_total: 0,
  more_mult: 1,
  override_value: null,
  post_scaling_total: 0,
  stat_key: "FullDPS",
};

const ROW = {
  combined_dps: 40_000,
  count: 1,
  dot_dps: 0,
  group_index: 1,
  group_label: "Spells",
  hit_dps: 40_000,
  share_percent: 100,
  skill_name: "Fireball",
};

const INSPECTION = {
  cell_breakdown: {
    label: "Total",
    parts: [
      {
        breakdown: {
          lines: [
            [
              { color: null, text: "2064 " },
              { color: "DISABLED", text: "(base)" },
            ],
          ],
          radius: null,
          tables: [
            {
              columns: [
                { label: "Str", right: false },
                { label: "Source", right: false },
              ],
              footer: null,
              label: null,
              rows: [
                [
                  { spans: [{ color: null, text: "72" }] },
                  { spans: [{ color: "LIFE", text: "Gem" }] },
                ],
              ],
            },
          ],
        },
        label: "Modifiers",
        mods: BREAKDOWN.entries,
      },
    ],
  },
  flags: { ChaosInoculation: false },
  full_dps_skills: [ROW],
  has_minion: false,
  non_finite_stats: { TotalEHP: "inf" },
  sections: [
    {
      group: 2,
      id: "Life",
      sub_sections: [
        {
          col_width: null,
          collapsed: false,
          extra: [],
          id: "Life",
          label: "Life",
          rows: [
            {
              cells: [{ id: "1.0.0.0", text: [{ color: "LIFE", text: "4,321" }] }],
              color: null,
              label: "Total",
            },
          ],
        },
      ],
      width: 1,
    },
  ],
  skill_choices: null,
  stats: { TotalDPS: 2000 },
  strings: { MainSkillName: "Fireball" },
  warnings: ["unknown mod"],
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("calcs IPC", () => {
  it("sends the optional skill target with the breakdown and inspection commands", async () => {
    const invoke = vi
      .fn<(command: string, args?: unknown) => Promise<unknown>>()
      .mockResolvedValueOnce(BREAKDOWN)
      .mockResolvedValueOnce(BREAKDOWN)
      .mockResolvedValueOnce(INSPECTION);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.getStatBreakdown("Life");
    await client.getStatBreakdown("FullDPS", { group_index: 1 });
    await expect(client.inspectCalcs({ group_index: 1 }, "1.0.0.0")).resolves.toStrictEqual(
      INSPECTION,
    );
    expect(invoke.mock.calls).toStrictEqual([
      ["get_stat_breakdown", { stat: "Life", target: undefined }],
      ["get_stat_breakdown", { stat: "FullDPS", target: { group_index: 1 } }],
      ["inspect_calcs", { cell: "1.0.0.0", target: { group_index: 1 } }],
    ]);
  });
});

describe("breakdown and Calcs inspection validators", () => {
  it("parses formula components and drops a null detail", () => {
    const parsed = parseOptionalStatBreakdown(
      {
        ...BREAKDOWN,
        components: [
          { detail: "Main", label: "Fireball", unit: "per_second", value: 40_000 },
          { detail: null, label: "Culling", unit: "multiplier", value: 1 },
        ],
      },
      "get_stat_breakdown",
    );
    expect(parsed?.components).toStrictEqual([
      { detail: "Main", label: "Fireball", unit: "per_second", value: 40_000 },
      { detail: undefined, label: "Culling", unit: "multiplier", value: 1 },
    ]);
    expect(parseOptionalStatBreakdown(BREAKDOWN, "get_stat_breakdown")?.components).toStrictEqual(
      [],
    );
  });

  it("rejects components with an unknown unit or a value that is not finite", () => {
    const component = { label: "Hit DPS", unit: "per_second", value: 1 };
    expect(() =>
      parseOptionalStatBreakdown(
        { ...BREAKDOWN, components: [{ ...component, unit: "seconds" }] },
        "get_stat_breakdown",
      ),
    ).toThrow("expected 'components[0].unit' to be a valid unit");
    expect(() =>
      parseOptionalStatBreakdown(
        { ...BREAKDOWN, components: [{ ...component, value: null }] },
        "get_stat_breakdown",
      ),
    ).toThrow("expected 'value' to be a finite number");
  });

  it("parses a Calcs inspection with its Full DPS rows", () => {
    expect(parseCalcsInspectView(INSPECTION, "inspect_calcs")).toStrictEqual(INSPECTION);
  });

  it("rejects Full DPS rows with numbers that are not finite", () => {
    for (const key of ["combined_dps", "count", "dot_dps", "hit_dps", "share_percent"]) {
      const row = { ...ROW, [key]: null };
      expect(() =>
        parseCalcsInspectView({ ...INSPECTION, full_dps_skills: [row] }, "inspect_calcs"),
      ).toThrow(`expected '${key}' to be a finite number`);
    }
    expect(() => parseCalcsInspectView({ ...INSPECTION, warnings: [1] }, "inspect_calcs")).toThrow(
      "warnings",
    );
    const badLine = {
      breakdown: { lines: ["2064"], radius: null, tables: [] },
      label: null,
      mod_table: null,
    };
    expect(() =>
      parseCalcsInspectView(
        { ...INSPECTION, cell_breakdown: { label: "Total", parts: [badLine] } },
        "inspect_calcs",
      ),
    ).toThrow("lines");
  });

  it("rejects Full DPS rows with negative, fractional, or unsafe group_index values", () => {
    for (const badIndex of [-0.5, -1, 1.5, Number.MAX_SAFE_INTEGER + 1, Number.POSITIVE_INFINITY]) {
      const row = { ...ROW, group_index: badIndex };
      expect(() =>
        parseCalcsInspectView({ ...INSPECTION, full_dps_skills: [row] }, "inspect_calcs"),
      ).toThrow("expected 'group_index' to be a non-negative safe integer");
    }
    expect(
      parseCalcsInspectView(
        { ...INSPECTION, full_dps_skills: [{ ...ROW, group_index: 0 }] },
        "inspect_calcs",
      ).full_dps_skills[0]?.group_index,
    ).toBe(0);
  });

  it("validates active_skill_part_counts as required non-negative integers matching active_skills", () => {
    const base = demoBuild("poe1", true);
    const [group] = base.skills;
    function withCounts(counts: unknown): unknown {
      return { ...base, skills: [{ ...group, active_skill_part_counts: counts }] };
    }
    expect(
      parseBuildView(withCounts([2]), "get_build_view").skills[0]?.active_skill_part_counts,
    ).toStrictEqual([2]);
    for (const bad of [undefined, [-1], [1.5], [Number.POSITIVE_INFINITY], [0, 2], []]) {
      expect(() => parseBuildView(withCounts(bad), "get_build_view")).toThrow(
        "active_skill_part_counts",
      );
    }
  });
});
