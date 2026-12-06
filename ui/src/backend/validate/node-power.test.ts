// Weapon sets and deltas read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../ipc";
import { parseNodePowerResult } from "./node-power";

const COMMAND = "compute_node_power";
const VALID = {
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
