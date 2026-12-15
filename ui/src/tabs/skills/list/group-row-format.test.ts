// Unit tests for Socket Group list row formatting (`SkillListControl:GetRowValue`).

// Null values mirror Rust Option<T>.
/* oxlint-disable unicorn/no-null */

// Weapon set numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import {
  formatSocketGroupRow,
  gemColorTokens,
  isSlotEnabled,
  socketGroupDisplayLabel,
} from "./group-row-format";
import type { SkillGroupView } from "../../../backend/types";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";
import { addSkillGroup } from "../../../backend/mock-edits";
import { parseBuildView } from "../../../backend/validate/build-view";
import { plainGem } from "../../../testing/fixtures/gems";

function blankGroup(overrides: Partial<SkillGroupView> = {}): SkillGroupView {
  const [group] = addSkillGroup(parseBuildView(VALID_BUILD_VIEW, "test"), null, null).skills;
  if (group === undefined) {
    throw new Error("expected a mock skill group");
  }
  return { ...group, ...overrides };
}

describe("socket group row formatting", () => {
  it("resolves displayLabel from label, active skills, <No active skills>, or ?", () => {
    expect(socketGroupDisplayLabel(blankGroup({ label: "Auras" }), true)).toBe("Auras");
    expect(socketGroupDisplayLabel(blankGroup({ active_skills: ["Fireball", "Arc"] }), true)).toBe(
      "Fireball, Arc",
    );
    expect(socketGroupDisplayLabel(blankGroup(), true)).toBe("<No active skills>");
    expect(socketGroupDisplayLabel(blankGroup(), false)).toBe("?");
  });

  it("marks PoE 1 inactive weapon swap slots as disabled, but not in PoE 2", () => {
    expect([
      isSlotEnabled("poe1", "Weapon 1", 1),
      isSlotEnabled("poe1", "Weapon 1", 2),
      isSlotEnabled("poe1", "Weapon 2 Swap", 1),
      isSlotEnabled("poe1", "Weapon 2 Swap", 2),
      isSlotEnabled("poe1", "Helmet", 2),
      isSlotEnabled("poe2", "Weapon 1", 2),
    ]).toStrictEqual([true, false, false, true, true, true]);
  });

  it("formats Forced Active, muted Disabled, FullDPS, and PoE 1 R-G-B-W tokens", () => {
    const group = blankGroup({
      enabled: true,
      gems: [
        { ...plainGem("Cleave"), color: "str", enabled: true },
        { ...plainGem("Grace"), color: "dex", enabled: true },
        { ...plainGem("Arc"), color: "int", enabled: false },
        { ...plainGem("Portal"), color: "none", enabled: true },
      ],
      include_in_full_dps: true,
      label: "Swap",
      slot: "Weapon 1 Swap",
    });

    const forcedMain = formatSocketGroupRow({
      evaluated: true,
      game: "poe1",
      group,
      isMain: true,
      weaponSet: 1,
    });
    expect(forcedMain).toStrictEqual({
      colors: [
        { char: "R", color: "str" },
        { char: "G", color: "dex" },
        { char: "W", color: "none" },
      ],
      disabled: true,
      fullDps: true,
      label: "Swap",
      mainSuffix: "(Forced Active)",
      muted: false,
    });

    const nonMain = formatSocketGroupRow({
      evaluated: true,
      game: "poe1",
      group,
      isMain: false,
      weaponSet: 1,
    });
    expect([nonMain.muted, nonMain.mainSuffix]).toStrictEqual([true, undefined]);
    expect(gemColorTokens(group, "poe2")).toStrictEqual([]);
    expect(gemColorTokens({ ...group, source: "Item:1:Sword" }, "poe1")).toStrictEqual([]);
  });
});
