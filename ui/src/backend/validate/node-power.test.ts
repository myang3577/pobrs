// Weapon sets and deltas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { demoBuild, demoTree } from "../mock-demo";
import { createIpcClient } from "../ipc";
import { mockNodePower } from "../mock-edits";
import { parseNodePowerResult } from "./node-power";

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
