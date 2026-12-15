import type { BuildView } from "../../../types";
import type { CrucibleNode } from "../../../types/affixes";
import { findItemOrThrow } from "../control-edits";

const NODE_COUNT = 5;
const ROOT_NODE = 0;
const TIER = 1;
const LINE = "Adds 2 to 6 Physical Damage";
const MODIFIER = {
  id: "WeaponTreeAddedPhysical1",
  label: `${LINE} - Tier: ${TIER}`,
};
const TAG = "{crucible}";

function mockCrucibleNodes(build: BuildView, itemId: number): readonly CrucibleNode[] {
  const item = findItemOrThrow(build, itemId);
  if (build.game !== "poe1" || !item.compatible_slots.includes("Weapon 1")) {
    return [];
  }
  const root: CrucibleNode = { options: [MODIFIER], selected: "" };
  const empty: CrucibleNode = { options: [], selected: "" };
  if (item.raw.includes(`${TAG}${LINE}`)) {
    return [{ ...root, selected: MODIFIER.id }, empty, empty, empty, empty];
  }
  return [root, empty, empty, empty, empty];
}

function mockCrucibleText(build: BuildView, itemId: number, selections: readonly string[]): string {
  const nodes = mockCrucibleNodes(build, itemId);
  if (
    nodes.length !== NODE_COUNT ||
    selections.length !== NODE_COUNT ||
    !selections.every(
      (id, index) => id === "" || nodes[index]?.options.some((mod) => mod.id === id) === true,
    )
  ) {
    throw new Error("invalid Crucible modifier selection");
  }
  const item = findItemOrThrow(build, itemId);
  const lines = item.raw.split("\n").filter((line) => !line.startsWith(TAG));
  if (selections[ROOT_NODE] === MODIFIER.id) {
    lines.push(`${TAG}${LINE}`);
  }
  return lines.join("\n");
}

export { mockCrucibleNodes, mockCrucibleText };
