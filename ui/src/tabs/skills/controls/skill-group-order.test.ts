// Group indexes and levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Fixtures use null for a missing slot, like the Rust `Option::None`.
/* oxlint-disable unicorn/no-null */

// The IPC client is a mutable type that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import type { IpcClient } from "../../../backend/types";
import { POE1_XML } from "../../../testing/test-support";
import { createMockClient } from "../../../backend/mock-backend";

/** A PoE 1 build with the groups `Main`, `B`, and `C`. `B` is the main group. */
async function threeGroups(): Promise<IpcClient> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/data");
  await client.importBuild(POE1_XML, "new");
  await client.addSkillGroup("B", null);
  await client.addSkillGroup("C", null);
  await client.setMainSocketGroup(2);
  return client;
}

/** The labels of the groups and the 1-based main group. */
async function groupOrder(client: IpcClient): Promise<[readonly (string | null)[], number]> {
  const build = await client.getBuildView();
  return [build?.skills.map((group) => group.label) ?? [], build?.main_socket_group ?? 0];
}

describe("mock skill group order commands", () => {
  it("moves a group and keeps the main group on the same group", async () => {
    const client = await threeGroups();
    await client.moveSkillGroup(1, 2);
    await expect(groupOrder(client)).resolves.toStrictEqual([["Main", "C", "B"], 3]);
    await client.moveSkillGroup(2, 0);
    await expect(groupOrder(client)).resolves.toStrictEqual([["B", "Main", "C"], 1]);
  });

  it("shifts the main group when another group moves across it", async () => {
    const client = await threeGroups();
    await client.moveSkillGroup(0, 2);
    await expect(groupOrder(client)).resolves.toStrictEqual([["B", "C", "Main"], 1]);
    await expect(client.moveSkillGroup(0, 5)).rejects.toThrow("not found: skill group 5");
  });

  it("duplicates a group after itself and shifts a later main group", async () => {
    const client = await threeGroups();
    await client.duplicateSkillGroup(0);
    await expect(groupOrder(client)).resolves.toStrictEqual([["Main", "Main", "B", "C"], 3]);
    await client.undoBuild();
    await expect(groupOrder(client)).resolves.toStrictEqual([["Main", "B", "C"], 2]);
  });

  it("appends a pasted group with its gem state and count", async () => {
    const client = await threeGroups();
    const view = await client.pasteSkillGroup({
      enabled: true,
      gems: [
        {
          corruption: "none",
          count: 0,
          enabled: false,
          level: 50,
          name_spec: "Arc",
          quality: 5,
        },
      ],
      include_in_full_dps: true,
      label: "Pasted",
      weapon_sets: { set1: true, set2: true, set3: true },
    });
    const pasted = view.skills.at(-1);
    expect(pasted?.label).toBe("Pasted");
    expect(pasted?.include_in_full_dps).toBe(true);
    expect(pasted?.gems[0]).toMatchObject({ color: "int", count: 1, enabled: false, level: 40 });
    await expect(
      client.pasteSkillGroup({
        enabled: true,
        gems: [],
        include_in_full_dps: false,
        weapon_sets: { set1: true, set2: true, set3: true },
      }),
    ).rejects.toThrow("pasted skill group has no gems");
  });
});
