// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import { createHistory, saveBuild } from "./mock-saved";
import { describe, expect, it } from "vitest";
import { blankBuild } from "./mock-demo";
import { createMockClient } from "./mock-backend";

function save(name: string): readonly string[] {
  return saveBuild(createHistory(), blankBuild("poe1", false), name);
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
    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>');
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
    await client.importBuild(exported.share_code);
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
    await client.importBuild(exported.xml);
    const fromXml = await client.getBuildView();
    expect(fromXml).toMatchObject({ bandit: "Oak", notes: "Endgame notes — 日本語" });
  });

  it("preserves PoE 2 game across share code round-trip", async () => {
    const client = createMockClient();
    await client.loadGameData("poe2", "/mock/poe2");
    await client.importBuild('<PathOfBuilding2><Build level="80"/></PathOfBuilding2>');
    await client.updateNotes("PoE 2 Spirit build");
    const exported = await client.exportBuild();

    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>');
    await client.importBuild(exported.share_code);
    const restored = await client.getBuildView();
    expect(restored).toMatchObject({ game: "poe2", notes: "PoE 2 Spirit build" });
  });

  it("rejects invalid share codes and malformed XML", async () => {
    const client = createMockClient();
    await expect(client.importBuild("short")).rejects.toThrow("not build XML or a share code");
    await expect(client.importBuild("not-valid-base64-share-code!!!")).rejects.toThrow(
      "not build XML or a share code",
    );
    await expect(client.importBuild("YWJjZGVmZ2hpamtsbW5vcHFyc3R1dnd4eXo=")).rejects.toThrow(
      "invalid share code",
    );
    await expect(client.importBuild("<Unknown/>")).rejects.toThrow("invalid build XML");
  });
});

describe("mock per-set snapshot swapping", () => {
  it("keeps independent items and skills per set", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/mock/poe1");
    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>');

    await client.setActiveItemSet(2);
    const emptyItems = await client.getBuildView();
    await client.equipCustomItem(
      "Amulet",
      "Rarity: RARE\nSet Two Amulet\nOnyx Amulet\n+20 to Strength",
    );
    await client.setActiveItemSet(1);
    const itemSet1 = await client.getBuildView();
    await client.setActiveItemSet(2);
    const itemSet2 = await client.getBuildView();

    await client.setActiveSkillSet(2);
    await client.addSkillGroup("Bossing", "Body Armour");
    await client.setActiveSkillSet(1);
    const skillSet1 = await client.getBuildView();
    await client.setActiveSkillSet(2);
    const skillSet2 = await client.getBuildView();

    expect({
      emptyCount: emptyItems?.items.length,
      set1Slots: itemSet1?.items.map((item) => item.slot),
      set2Slots: itemSet2?.items.map((item) => item.slot),
      skillSet1HasMain: skillSet1?.skills.some((group) => group.label === "Main"),
      skillSet2Labels: skillSet2?.skills.map((group) => group.label),
    }).toStrictEqual({
      emptyCount: 0,
      set1Slots: ["Ring 1"],
      set2Slots: ["Amulet"],
      skillSet1HasMain: true,
      skillSet2Labels: ["Bossing"],
    });
  });

  it("keeps independent passive trees and configs per set", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/mock/poe1");
    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>');

    await client.setActiveSpec(2);
    const emptySpec = await client.getBuildView();
    await client.allocatePassiveNodes([2], 0);
    await client.setActiveSpec(1);
    const spec1 = await client.getBuildView();
    await client.setActiveSpec(2);
    const spec2 = await client.getBuildView();

    await client.setActiveConfigSet(2);
    await client.setConfigInput("enemyLevel", { type: "number", value: 99 });
    await client.setActiveConfigSet(1);
    const config1 = await client.getBuildView();
    await client.setActiveConfigSet(2);
    const config2 = await client.getBuildView();

    expect({
      config1Level: config1?.config.find((entry) => entry.name === "enemyLevel")?.value,
      config2Level: config2?.config.find((entry) => entry.name === "enemyLevel")?.value,
      emptySpecNodes: emptySpec?.allocated_nodes,
      spec1Nodes: spec1?.allocated_nodes,
      spec2Nodes: spec2?.allocated_nodes,
    }).toStrictEqual({
      config1Level: "84",
      config2Level: "99",
      emptySpecNodes: [1],
      spec1Nodes: [1, 2, 3, 4],
      spec2Nodes: [1, 2],
    });
  });
});
