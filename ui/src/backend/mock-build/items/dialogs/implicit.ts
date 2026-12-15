// Demo implementation of PoE 1 Add Implicit dialog queries and edits.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  ARMOUR_PATTERN,
  SHIELD_PATTERN,
  findItem,
  isEnchantLine,
  joinImplicitSections,
  mockPreviews,
  splitImplicitSections,
} from "./shared";
import type {
  AddImplicitRequest,
  BuildView,
  ImplicitSourceId,
  ImplicitSourceOptions,
  ItemAffixPreviews,
  ItemImplicitOptions,
} from "../../../types";

const MOCK_EXARCH_MODS = [
  {
    id: "MockExarchFire1",
    label: "+(10-12)% to Fire Resistance",
    lines: ["+(10-12)% to Fire Resistance"],
  },
  {
    id: "MockExarchFire2",
    label: "+(13-15)% to Fire Resistance",
    lines: ["+(13-15)% to Fire Resistance"],
  },
] as const;

const MOCK_EATER_MODS = [
  {
    id: "MockEaterCold1",
    label: "+(10-12)% to Cold Resistance",
    lines: ["+(10-12)% to Cold Resistance"],
  },
] as const;

const MOCK_VESTIGIAL_MODS = [
  {
    id: "MockVestigialFrenzy",
    label: "+1 to Maximum Frenzy Charges",
    lines: ["+1 to Maximum Frenzy Charges"],
    unique_title: "Darkray Vectors",
  },
] as const;

function appendEldritchSources(
  sources: ImplicitSourceOptions[],
  influences: readonly string[],
): void {
  if (influences.includes("Searing Exarch")) {
    sources.push({
      groups: [{ label: "+#% to Fire Resistance", mods: MOCK_EXARCH_MODS }],
      id: "exarch",
      label: "Searing Exarch",
    });
  }
  if (influences.includes("Eater of Worlds")) {
    sources.push({
      groups: [{ label: "+#% to Cold Resistance", mods: MOCK_EATER_MODS }],
      id: "eater",
      label: "Eater of Worlds",
    });
  }
}

function mockItemImplicitOptions(build: BuildView, itemId: number): ItemImplicitOptions {
  if (build.game !== "poe1") {
    return { sources: [] };
  }
  const { base_name: baseName, influences, rarity } = findItem(build, itemId).craft_state;
  const sources: ImplicitSourceOptions[] = [];
  if (rarity === "UNIQUE" && (ARMOUR_PATTERN.test(baseName) || SHIELD_PATTERN.test(baseName))) {
    sources.push({
      groups: MOCK_VESTIGIAL_MODS.map((mod) => ({ label: mod.label, mods: [mod] })),
      id: "vestigial",
      label: "Vestigial",
    });
  }
  if (rarity !== "UNIQUE" && rarity !== "RELIC" && ARMOUR_PATTERN.test(baseName)) {
    appendEldritchSources(sources, influences);
  }
  sources.push({ groups: [], id: "custom", label: "Custom" });
  return { sources };
}

function applyEldritchMock(
  implicits: readonly string[],
  source: "eater" | "exarch",
  modId: string,
): string[] {
  let flag = "{eater}";
  let pool: readonly { readonly id: string; readonly lines: readonly string[] }[] = MOCK_EATER_MODS;
  if (source === "exarch") {
    flag = "{exarch}";
    pool = MOCK_EXARCH_MODS;
  }
  const found = pool.find((entry) => entry.id === modId);
  const kept = implicits.filter((line) => !line.includes(flag));
  if (found === undefined) {
    return kept;
  }
  return [...kept, ...found.lines.map((line) => `${flag}${line}`)];
}

function mockAddImplicitText(
  build: BuildView,
  itemId: number,
  request: AddImplicitRequest,
): string {
  const { header, implicits, rest } = splitImplicitSections(findItem(build, itemId).raw);
  if (request.source === "custom") {
    return joinImplicitSections(header, [...implicits, `{custom}${request.text.trim()}`], rest);
  }
  if (request.source === "vestigial") {
    const found = MOCK_VESTIGIAL_MODS.find((entry) => entry.id === request.mod_id);
    const kept = implicits.filter((line) => isEnchantLine(line) || line.includes("{scourge}"));
    const added = found?.lines.map((line) => `{vestigial}${line}`) ?? [];
    return joinImplicitSections(header, [...kept, ...added], rest);
  }
  const next = applyEldritchMock(implicits, request.source, request.mod_id);
  return joinImplicitSections(header, next, rest);
}

function mockImplicitModPreviews(
  build: BuildView,
  itemId: number,
  query: { readonly modIds: readonly string[]; readonly source: ImplicitSourceId },
): ItemAffixPreviews {
  return mockPreviews(
    build,
    itemId,
    query.modIds.map((id) => {
      if (query.source === "custom") {
        return mockAddImplicitText(build, itemId, { source: "custom", text: id });
      }
      return mockAddImplicitText(build, itemId, { mod_id: id, source: query.source });
    }),
  );
}

export { mockAddImplicitText, mockImplicitModPreviews, mockItemImplicitOptions };
