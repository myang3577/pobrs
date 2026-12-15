// The state of the Calcs comparison: the calculation of each build, the hovered row, and the
// Shown rows.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CalcsInspectView, CalcsSkillTarget } from "../../../backend/types";
import type { CompareCalcRow, CompareCalcSection } from "./calc-rows";
import { useCallback, useMemo, useState } from "react";
import type { CompareViewProps } from "../compare-view-props";
import type { EffectHover } from "./header/CompareEffectLines";
import type { SideCalcs } from "./header/use-side-calcs";
import { compareCalcSections } from "./calc-rows";
import { useCalcsDifferences } from "./use-calcs-differences";
import { useObjectRevision } from "./use-object-revision";
import { usePinnedRow } from "./breakdown/use-pinned-row";
import { useSideCalcs } from "./header/use-side-calcs";

interface CompareCalcsState {
  readonly primaryCalcs: SideCalcs;
  readonly comparedCalcs: SideCalcs;
  readonly sections: readonly CompareCalcSection[];
  /** The error of the query of the rows whose breakdowns differ. */
  readonly differencesError: string | undefined;
  /** Whether both builds and the rows whose breakdowns differ are calculated. */
  readonly loaded: boolean;
  readonly onlyDifferences: boolean;
  readonly setOnlyDifferences: (only: boolean) => void;
  /** The row whose breakdown shows: the pinned row, or else the hovered row. */
  readonly shown: CompareCalcRow | undefined;
  readonly pinned: CompareCalcRow | undefined;
  readonly handleHover: (row: CompareCalcRow) => void;
  readonly handleHoverEnd: () => void;
  /**
   * A click on a row, or on no row when `undefined`. In PoE 2, it pins the breakdown of the row,
   * or unpins it, as upstream `calcsPinnedColData`.
   */
  readonly handlePin: (row?: CompareCalcRow) => void;
  /** The hovered buff or curse line of a build. */
  readonly effect: EffectHover | undefined;
  readonly handleEffectHover: (hover: EffectHover) => void;
  readonly handleEffectHoverEnd: () => void;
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

/** The cell whose breakdown a side calculates: of the shown row, or of its hovered effect line. */
function sideCell(
  row: CompareCalcRow | undefined,
  effect: EffectHover | undefined,
  side: EffectHover["side"],
): string | undefined {
  if (row?.cellId !== undefined) {
    return row.cellId;
  }
  if (effect?.side === side) {
    return effect.cellId;
  }
  return undefined;
}

/** A hovered thing: its value, the hover, and the end of the hover. */
function useHover<TValue>(): readonly [TValue | undefined, (value: TValue) => void, () => void] {
  const [value, setValue] = useState<TValue>();
  const handleHoverEnd = useCallback(() => {
    setValue(undefined);
  }, []);
  return [value, setValue, handleHoverEnd];
}

/** Calculates both builds, with the breakdown of the hovered or pinned row. */
function useCompareCalcs(props: CompareViewProps): CompareCalcsState {
  const {
    compared,
    primary,
    viewState: { calcs },
    workbench,
  } = props;
  const [hovered, handleHover, handleHoverEnd] = useHover<CompareCalcRow>();
  const [pinned, handlePin] = usePinnedRow(primary.game === "poe2");
  const [effect, handleEffectHover, handleEffectHoverEnd] = useHover<EffectHover>();
  const shown = pinned ?? hovered;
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
    sideCell(shown, effect, "primary"),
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
    sideCell(shown, effect, "compared"),
  );
  const differences = useCalcsDifferences(
    calcs.onlyDifferences,
    [primaryCalcs, comparedCalcs],
    fetchDifferences,
  );
  return {
    comparedCalcs,
    differencesError: differences.error,
    effect,
    handleEffectHover,
    handleEffectHoverEnd,
    handleHover,
    handleHoverEnd,
    handlePin,
    loaded:
      primaryCalcs.inspected.status === "ready" &&
      comparedCalcs.inspected.status === "ready" &&
      !differences.loading,
    onlyDifferences: calcs.onlyDifferences,
    pinned,
    primaryCalcs,
    sections: compareCalcSections(
      primaryCalcs.inspected.sections,
      comparedCalcs.inspected.sections,
      differences.differing,
    ),
    setOnlyDifferences: calcs.setOnlyDifferences,
    shown,
  };
}

export { useCompareCalcs };
