// The labels of the skill rows, which differ between the Calcs tab and the Compare tab.

/** Labels of the rows that differ between the Calcs tab and the Compare tab. */
interface SkillSelectLabels {
  /** Label of the socket group row. `undefined` shows the Calcs tab label. */
  readonly socketGroup: string | undefined;
  readonly stages: string;
  /** Label of the mines row. `undefined` leaves the row out. */
  readonly mines: string | undefined;
}

/** The labels of `View Skill Details` of the Calcs tab. */
const CALCS_TAB_LABELS: SkillSelectLabels = {
  mines: "Active Mines",
  socketGroup: undefined,
  stages: "Skill Stages",
};

export { CALCS_TAB_LABELS };
export type { SkillSelectLabels };
