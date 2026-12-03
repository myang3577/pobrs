// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

import type { BuildView, SkillGroupView } from "../types";

function updateGroup(
  build: BuildView,
  groupIndex: number,
  update: (group: SkillGroupView) => SkillGroupView,
): BuildView {
  if (build.skills[groupIndex] === undefined) {
    throw new Error(`skill group ${groupIndex} not found in the active build`);
  }
  const skills = build.skills.map((group, index) => {
    if (index === groupIndex) {
      return update(group);
    }
    return group;
  });
  return { ...build, skills };
}

function trimmedOrNull(value: string | null): string | null {
  const trimmed = value?.trim();
  if (trimmed === undefined || trimmed === "") {
    return null;
  }
  return trimmed;
}

/** Mirrors the desktop rules: PoE 1 only, a slot is needed, and a slot holds one imbued support. */
function setImbuedSupport(
  build: BuildView,
  groupIndex: number,
  imbuedSupport: string | null,
): BuildView {
  const name = trimmedOrNull(imbuedSupport);
  return updateGroup(build, groupIndex, (group) => {
    if (name !== null) {
      if (build.game !== "poe1") {
        throw new Error("only PoE 1 skill groups have an imbued support");
      }
      if (group.slot === null) {
        throw new Error("an imbued support needs a skill group that is socketed in a slot");
      }
      const slotTaken = build.skills.some(
        (other, index) =>
          index !== groupIndex && other.slot === group.slot && other.imbued_support !== null,
      );
      if (slotTaken) {
        throw new Error(`slot '${group.slot}' already has an imbued support`);
      }
    }
    return { ...group, imbued_support: name };
  });
}

export { setImbuedSupport, updateGroup };
