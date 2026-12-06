// Deltas, levels, and indexes read clearer as literals.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../ipc";
import { parseSupportRankingResult } from "./support-ranking";

const COMMAND = "rank_support_gems";
const ENTRY = {
  color: "int",
  delta: 142_300,
  gem_id: "Metadata/Items/Gems/SupportGemControlledDestruction",
  level: 20,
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

describe("support ranking IPC", () => {
  it("sends camelCase arguments with null overrides and reads the ranking", async () => {
    const invoke = vi.fn<(cmd: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValue(RANKING);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });

    const client = createIpcClient();
    const input = { groupIndex: 1, level: null, quality: 20, stat: "combined_dps" } as const;
    await expect(client.rankSupportGems(input)).resolves.toStrictEqual(RANKING);
    expect(invoke).toHaveBeenCalledExactlyOnceWith(COMMAND, {
      groupIndex: 1,
      level: null,
      quality: 20,
      stat: "combined_dps",
    });
  });

  it.each([
    [{ ...RANKING, stat: "life" }, "expected 'stat' to be a support rank stat"],
    [{ ...RANKING, baseline_value: Number.NaN }, "expected 'baseline_value' to be a finite number"],
    [{ ...RANKING, group_index: -1 }, "expected 'group_index' to be a non-negative integer"],
    [withEntry({ delta: Infinity }), "expected 'delta' to be a finite number"],
    [withEntry({ relative_delta: "big" }), "expected 'relative_delta' to be a finite number"],
    [withEntry({ level: 20.5 }), "expected 'level' to be a non-negative integer"],
    [withEntry({ quality: -1 }), "expected 'quality' to be a non-negative integer"],
    [withEntry({ color: "red" }), "expected 'color' to be str, dex, int, or none"],
  ])("rejects an invalid response %#", (payload, message) => {
    expect(() => parseSupportRankingResult(payload, COMMAND)).toThrow(message);
  });
});
