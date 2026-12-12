import type { BuildView, CalcsInspectView, StatDelta } from "../../backend/types";
import { mockCalcSections } from "../../backend/mock-build/skills";

const NONE = 0;

/** A change of a stat as the backend gives it. */
function statChange(stat: string, before: number, after: number): StatDelta {
  const delta = after - before;
  let sign = "";
  if (delta > NONE) {
    sign = "+";
  }
  return { after, before, delta, improved: delta > NONE, line: `${sign}${delta} ${stat}`, stat };
}

/** A stubbed Calcs inspection response with an overridden `TotalDPS`. */
function stubInspection(build: BuildView, totalDps: number): CalcsInspectView {
  return {
    cell_breakdown: undefined,
    flags: build.flags,
    full_dps_skills: build.full_dps_skills,
    has_minion: false,
    non_finite_stats: build.non_finite_stats,
    sections: mockCalcSections(build, { ...build.stats, TotalDPS: totalDps }),
    skill_choices: build.skill_choices,
    stats: { ...build.stats, TotalDPS: totalDps },
    strings: build.strings,
    warnings: build.warnings,
  };
}

export { statChange, stubInspection };
