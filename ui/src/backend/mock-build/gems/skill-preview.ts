// The demo stat change of a toggle reads clearer with literal amounts.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, SkillEditPreview, StatDelta } from "../../types";

const DEMO_DPS = 1000;

/** Whether the group or the gem of `edit` is enabled now. */
function enabledNow(
  build: BuildView,
  edit: Exclude<SkillEditPreview, { readonly kind: "choose_gem" }>,
): boolean {
  const group = build.skills[edit.group_index];
  if (group === undefined) {
    throw new Error(`skill group ${edit.group_index} not found in the active build`);
  }
  if (edit.kind === "toggle_group") {
    return group.enabled;
  }
  const gem = group.gems[edit.gem_index];
  if (gem === undefined) {
    throw new Error(`gem ${edit.gem_index} of skill group ${edit.group_index} not found`);
  }
  return gem.enabled;
}

function demoDelta(delta: number, sign: "-" | "+"): StatDelta {
  return {
    after: DEMO_DPS + delta,
    before: DEMO_DPS,
    delta,
    improved: delta > 0,
    line: `${sign}${Math.abs(delta)} Hit DPS`,
    stat: "TotalDPS",
  };
}

/** Checks that the gem slot of a gem choice exists. */
function checkGemSlot(build: BuildView, groupIndex: number, gemIndex: number): void {
  const group = build.skills[groupIndex];
  if (group === undefined) {
    throw new Error(`skill group ${groupIndex} not found in the active build`);
  }
  if (gemIndex > group.gems.length) {
    throw new Error(`gem slot ${gemIndex} of skill group ${groupIndex} not found`);
  }
}

/**
 * A demo stat change of a skill edit: a toggle off loses a tenth of the demo DPS and a toggle on
 * gains it, as does a gem choice. The demo gems have no quality stats, so a quality change
 * changes nothing.
 */
function mockSkillEditPreview(build: BuildView, edit: SkillEditPreview): readonly StatDelta[] {
  if (edit.kind === "choose_gem") {
    checkGemSlot(build, edit.group_index, edit.gem_index);
    return [demoDelta(DEMO_DPS / 10, "+")];
  }
  const enabled = enabledNow(build, edit);
  if (edit.kind === "gem_quality") {
    return [];
  }
  if (enabled) {
    return [demoDelta(-DEMO_DPS / 10, "-")];
  }
  return [demoDelta(DEMO_DPS / 10, "+")];
}

export { mockSkillEditPreview };
