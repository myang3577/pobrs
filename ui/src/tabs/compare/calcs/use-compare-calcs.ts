// The state of the Calcs comparison: the calculation of each build, the hovered row, and the
// Shown rows.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CalcsInspectView, CalcsSkillTarget } from "../../../backend/types";
import type { CompareCalcRow, CompareCalcSection } from "./calc-rows";
import { useCallback, useMemo, useState } from "react";
import type { CompareViewProps } from "../compare-view-props";
import type { SideCalcs } from "./use-side-calcs";
import { compareCalcSections } from "./calc-rows";
import { useCalcsDifferences } from "./use-calcs-differences";
import { useObjectRevision } from "./use-object-revision";
import { useSideCalcs } from "./use-side-calcs";

interface CompareCalcsState {
  readonly primaryCalcs: SideCalcs;
  readonly comparedCalcs: SideCalcs;
  readonly sections: readonly CompareCalcSection[];
  /** The error of the query of the rows whose breakdowns differ. */
  readonly differencesError: string | undefined;
  readonly onlyDifferences: boolean;
  readonly setOnlyDifferences: (only: boolean) => void;
  /** The row whose breakdown shows. */
  readonly hovered: CompareCalcRow | undefined;
  readonly handleHover: (row: CompareCalcRow) => void;
  readonly handleHoverEnd: () => void;
}

type InspectCalcs = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;
type FetchDifferences = (
  primary: CalcsSkillTarget,
  compared: CalcsSkillTarget,
) => Promise<readonly string[]>;

/** The queries of the compared build at `index`. */
function useComparedQueries({
  index,
  workbench,
}: CompareViewProps): readonly [InspectCalcs, FetchDifferences] {
  const { compare } = workbench;
  return useMemo(() => {
    async function inspect(target: CalcsSkillTarget, cell?: string): Promise<CalcsInspectView> {
      return compare.inspectComparedCalcs(index, target, cell);
    }
    async function differences(
      own: CalcsSkillTarget,
      other: CalcsSkillTarget,
    ): Promise<readonly string[]> {
      return compare.compareCalcsDifferences(index, own, other);
    }
    return [inspect, differences] as const;
  }, [compare, index]);
}

/** Calculates both builds, with the breakdown of the hovered row. */
function useCompareCalcs(props: CompareViewProps): CompareCalcsState {
  const { compared, primary, viewState, workbench } = props;
  const { calcs } = viewState;
  const { onlyDifferences, setOnlyDifferences } = calcs;
  const [hovered, setHovered] = useState<CompareCalcRow>();
  const [inspectCompared, fetchDifferences] = useComparedQueries(props);
  const primaryCalcs = useSideCalcs(
    {
      build: primary,
      inspectCalcs: workbench.inspectCalcs,
      options: calcs.primaryOptions,
      revision: workbench.buildRevision,
      setOptions: calcs.setPrimaryOptions,
      setTarget: calcs.setPrimaryTarget,
      target: calcs.primaryTarget,
    },
    hovered?.cellId,
  );
  const comparedCalcs = useSideCalcs(
    {
      build: compared,
      inspectCalcs: inspectCompared,
      options: calcs.comparedOptions,
      revision: useObjectRevision(compared),
      setOptions: calcs.setComparedOptions,
      setTarget: calcs.setComparedTarget,
      target: calcs.comparedTarget,
    },
    hovered?.cellId,
  );
  const differences = useCalcsDifferences(
    onlyDifferences,
    [primaryCalcs, comparedCalcs],
    fetchDifferences,
  );
  const handleHoverEnd = useCallback(() => {
    setHovered(undefined);
  }, []);
  return {
    comparedCalcs,
    differencesError: differences.error,
    handleHover: setHovered,
    handleHoverEnd,
    hovered,
    onlyDifferences,
    primaryCalcs,
    sections: compareCalcSections(
      primaryCalcs.inspected.sections,
      comparedCalcs.inspected.sections,
      differences.differing,
    ),
    setOnlyDifferences,
  };
}

export { useCompareCalcs };
