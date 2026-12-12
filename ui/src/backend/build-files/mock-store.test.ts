// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { saveBuild, savedList } from "./mock-store";
import { blankBuild } from "../mock-demo";
import { createHistory } from "./mock-history";
import { createMockClient } from "../mock-backend";

/** Build XML that embeds `payload` like a mock export. */
function mockXml(payload: unknown): string {
  const bytes = new TextEncoder().encode(JSON.stringify(payload));
  const binary = Array.from(bytes, (byte) => String.fromCodePoint(byte)).join("");
  return `<PathOfBuilding><!--pobrs-mock:${btoa(binary)}--></PathOfBuilding>`;
}

function save(name: string): readonly string[] {
  const history = createHistory();
  saveBuild(history, blankBuild("poe1", false), name);
  return savedList(history).builds.map(({ path }) => path);
}

describe("mock saved build names", () => {
  it("rejects Windows reserved device names, also before a dot", () => {
    for (const name of [
      "CON",
      "nul",
      "Aux",
      "PRN",
      "COM1",
      "com9",
      "LPT5",
      "CON.foo",
      "nul.tar.gz",
    ]) {
      expect(() => save(name)).toThrow("reserved device name");
    }
    for (const name of ["CONSOLE", "COM0", "COM10", "LPT", "my CON", "xCON.foo"]) {
      expect(save(name)).toStrictEqual([name]);
    }
  });

  it("limits the file name to 255 UTF-8 bytes", () => {
    expect(save("漢".repeat(80))).toHaveLength(1);
    expect(save("a".repeat(251))).toHaveLength(1);
    for (const name of ["漢".repeat(84), "😀".repeat(64), "a".repeat(252)]) {
      expect(() => save(name)).toThrow("too long");
    }
    expect(save("😀".repeat(62))).toHaveLength(1);
  });

  it("rejects C1 control characters", () => {
    expect(() => save("a\u0085b")).toThrow("forbidden character");
    expect(() => save("a\u009Fb")).toThrow("forbidden character");
    expect(() => save("a\u0080b")).toThrow("forbidden character");
  });
});

describe("mock export and import round-trip", () => {
  it("preserves edited PoE 1 build state across share code and XML round-trips", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/mock/poe1");
    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>', "new");
    await client.setBuildHeader({
      ascendancyName: "Berserker",
      bandit: "Oak",
      className: "Marauder",
      level: 97,
    });
    await client.updateNotes("Endgame notes — 日本語");
    await client.allocatePassiveNodes([5, 6], 0);
    await client.addSkillGroup("Utility", "Gloves");
    await client.equipCustomItem(
      "Amulet",
      "Rarity: RARE\nSolar Charm\nJade Amulet\n+40 to maximum Life",
    );
    await client.setConfigInput("enemyLevel", { type: "number", value: 85 });

    const exported = await client.exportBuild();
    await client.newBuild("poe1");
    await client.importBuild(exported.share_code, "new");
    const fromCode = await client.getBuildView();

    expect({
      ascend: fromCode?.ascend_class_name,
      bandit: fromCode?.bandit,
      enemyLevel: fromCode?.config.find((entry) => entry.name === "enemyLevel")?.value,
      hasAmulet: fromCode?.items.some((item) => item.slot === "Amulet"),
      hasNode6: fromCode?.allocated_nodes.includes(6),
      hasUtilitySkill: fromCode?.skills.some((group) => group.label === "Utility"),
      level: fromCode?.level,
      notes: fromCode?.notes,
    }).toStrictEqual({
      ascend: "Berserker",
      bandit: "Oak",
      enemyLevel: "85",
      hasAmulet: true,
      hasNode6: true,
      hasUtilitySkill: true,
      level: 97,
      notes: "Endgame notes — 日本語",
    });

    await client.newBuild("poe1");
    await client.importBuild(exported.xml, "new");
    const fromXml = await client.getBuildView();
    expect(fromXml).toMatchObject({ bandit: "Oak", notes: "Endgame notes — 日本語" });
  });

  it("preserves PoE 2 game across share code round-trip", async () => {
    const client = createMockClient();
    await client.loadGameData("poe2", "/mock/poe2");
    await client.importBuild('<PathOfBuilding2><Build level="80"/></PathOfBuilding2>', "new");
    await client.updateNotes("PoE 2 Spirit build");
    const exported = await client.exportBuild();

    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>', "new");
    await client.importBuild(exported.share_code, "new");
    const restored = await client.getBuildView();
    expect(restored).toMatchObject({ game: "poe2", notes: "PoE 2 Spirit build" });
  });

  it("accepts build XML with an XML prolog", async () => {
    const client = createMockClient();
    const summary = await client.importBuild(
      '<?xml version="1.0" encoding="UTF-8"?>\n<PathOfBuilding2><Build level="80"/></PathOfBuilding2>',
      "new",
    );
    expect(summary.game).toBe("poe2");
  });

  it("rejects an export payload with malformed set snapshots", async () => {
    const client = createMockClient();
    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>', "new");
    const build = await client.updateNotes("Tampered");
    const emptySets = { config_set: {}, item_set: {}, skill_set: {}, tree_spec: {} };
    const badItemSet = { "2": { items: "Ring 1", use_second_weapon_set: false } };
    await expect(
      client.importBuild(mockXml({ build, sets: emptySets }), "new"),
    ).resolves.toMatchObject({
      game: "poe1",
    });
    await expect(
      client.importBuild(mockXml({ build, sets: { ...emptySets, item_set: badItemSet } }), "new"),
    ).rejects.toThrow("invalid build XML payload");
  });

  it("rejects invalid share codes and malformed XML", async () => {
    const client = createMockClient();
    await expect(client.importBuild("short", "new")).rejects.toThrow(
      "not build XML or a share code",
    );
    await expect(client.importBuild("not-valid-base64-share-code!!!", "new")).rejects.toThrow(
      "not build XML or a share code",
    );
    await expect(client.importBuild("YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=", "new")).rejects.toThrow(
      "invalid share code",
    );
    await expect(client.importBuild("<Unknown/>", "new")).rejects.toThrow("invalid build XML");
  });
});
