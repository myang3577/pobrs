import type { BuildView, SkillGroupView } from "../../backend/types";

const FIRST = 1;
const EMPTY = 0;

/** Clamps a 1-based position to `[1, count]`. `undefined` when `count` is zero. */
function clampOneBased(selected: number, count: number): number | undefined {
  if (count <= EMPTY) {
    return undefined;
  }
  return Math.min(Math.max(selected, FIRST), count);
}

/** The main skill group and its 0-based index, clamped to `[1, skills.length]`. */
function mainSkillGroup(
  build: BuildView,
): { readonly group: SkillGroupView; readonly groupIndex: number } | undefined {
  const position = clampOneBased(build.main_socket_group, build.skills.length);
  if (position === undefined) {
    return undefined;
  }
  const groupIndex = position - FIRST;
  const group = build.skills[groupIndex];
  if (group === undefined) {
    return undefined;
  }
  return { group, groupIndex };
}

export { clampOneBased, mainSkillGroup };
