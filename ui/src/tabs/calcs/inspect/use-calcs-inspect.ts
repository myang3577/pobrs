// Hook options contain functions and BuildView objects.

import type {
  BuildView,
  CalcSectionView,
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdown,
} from "../../../backend/types";
import { calcsTargetKey, createSelection, isSelectionValid } from "./inspect-target";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { CalcsOptionValues } from "../sections/calcs-options";
import type { StoredSelection } from "./inspect-target";
import { errorMessage } from "../../../backend/ipc";

/** Backend query that calculates the build for the Calcs tab. */
type InspectCalcs = (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;

interface CalcsInspectRequest {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly inspectCalcs: InspectCalcs;
  readonly options: CalcsOptionValues;
  /** Cell whose breakdown is open. */
  readonly cell: string | undefined;
  /** Increments when external navigation resets the selection back to Main Skill. */
  readonly targetResetCount?: number | undefined;
  /** The skill that the tab shows when it opens. `undefined` shows the main skill. */
  readonly initialTarget?: CalcsSkillTarget | undefined;
  /** Target used when no explicit selection is active or after a selection is invalidated. */
  readonly fallbackTarget?: CalcsSkillTarget | undefined;
}

interface CalcsInspectState {
  /** The build with the stats of the selected skill. */
  readonly build: BuildView | undefined;
  readonly sections: readonly CalcSectionView[];
  readonly cellBreakdown: CellBreakdown | undefined;
  /** Whether the skill has a minion to show. */
  readonly hasMinion: boolean;
  readonly status: "error" | "loading" | "ready";
  readonly error: string | undefined;
}

interface CalcsInspectController extends CalcsInspectState {
  /** Skill to calculate. `undefined` shows the main skill of the build. */
  readonly target: CalcsSkillTarget | undefined;
  /** Selects a skill. Without a target, the tab shows the main skill. */
  readonly setTarget: (target?: CalcsSkillTarget) => void;
}

interface InspectionQuery {
  readonly key: string;
  readonly skillKey: string;
  readonly targetKey: string;
  readonly target: CalcsSkillTarget;
  readonly cell: string | undefined;
}

interface LoadedInspection extends InspectionQuery {
  /** Whether the skill has a minion, as of the last view. */
  readonly hasMinion: boolean;
  readonly view: CalcsInspectView | undefined;
  readonly error: string | undefined;
}

const ZERO = 0;

async function requestView(
  inspectCalcs: InspectCalcs,
  { cell, target }: InspectionQuery,
): Promise<CalcsInspectView> {
  if (cell === undefined) {
    return inspectCalcs(target);
  }
  return inspectCalcs(target, cell);
}

type InspectionResult = Pick<LoadedInspection, "error" | "view">;

async function loadInspection(
  inspectCalcs: InspectCalcs,
  query: InspectionQuery,
): Promise<InspectionResult> {
  try {
    return { error: undefined, view: await requestView(inspectCalcs, query) };
  } catch (error) {
    return { error: errorMessage(error), view: undefined };
  }
}

/** Whether the skill of `query` has a minion, as of the last view of that skill. */
function knownMinion(query: InspectionQuery, loaded: LoadedInspection | undefined): boolean {
  return loaded?.skillKey === query.skillKey && loaded.hasMinion;
}

function withInspection(build: BuildView, view: CalcsInspectView): BuildView {
  return {
    ...build,
    flags: view.flags,
    full_dps_skills: view.full_dps_skills,
    non_finite_stats: view.non_finite_stats,
    skill_choices: view.skill_choices,
    stats: view.stats,
    strings: view.strings,
    warnings: view.warnings,
  };
}

/** The target of the backend query. The main skill and the default options have no fields. */
function queryTarget(
  target: CalcsSkillTarget | undefined,
  options: CalcsOptionValues,
): CalcsSkillTarget {
  return {
    ...target,
    ...(options.mode !== "effective" && { mode: options.mode }),
    ...(options.showMinion && { show_minion: true }),
  };
}

function buildInspectionQuery(
  { build, buildRevision, cell, options }: CalcsInspectRequest,
  selected: CalcsSkillTarget | undefined,
): InspectionQuery | undefined {
  if (build?.evaluated !== true) {
    return undefined;
  }
  const target = queryTarget(selected, options);
  const targetKey = calcsTargetKey(target);
  return {
    cell,
    key: `${targetKey}@${buildRevision}#${cell ?? ""}`,
    skillKey: calcsTargetKey(selected),
    target,
    targetKey,
  };
}

const NO_SECTIONS: readonly CalcSectionView[] = [];
const NOT_LOADED = { cellBreakdown: undefined, hasMinion: false, sections: NO_SECTIONS } as const;

function loadedState(
  build: BuildView,
  view: CalcsInspectView,
): Pick<CalcsInspectState, "build" | "cellBreakdown" | "hasMinion" | "sections"> {
  return {
    build: withInspection(build, view),
    cellBreakdown: view.cell_breakdown,
    hasMinion: view.has_minion,
    sections: view.sections,
  };
}

/** What shows until the response of `query`: the last response for the same target. */
function pendingState(
  build: BuildView,
  query: InspectionQuery,
  loaded: LoadedInspection | undefined,
): CalcsInspectState {
  const hasMinion = knownMinion(query, loaded);
  const base = {
    ...NOT_LOADED,
    build: undefined,
    error: undefined,
    hasMinion,
    status: "loading",
  } as const;
  if (loaded?.view !== undefined && loaded.targetKey === query.targetKey) {
    const state = { ...base, ...loadedState(build, loaded.view) };
    if (loaded.cell === query.cell) {
      return state;
    }
    return { ...state, cellBreakdown: undefined };
  }
  if (Object.keys(query.target).length === ZERO) {
    // The stats of the build are those of the main skill.
    return { ...base, build };
  }
  return base;
}

function deriveState(
  build: BuildView | undefined,
  query: InspectionQuery | undefined,
  loaded: LoadedInspection | undefined,
): CalcsInspectState {
  if (build === undefined || query === undefined) {
    return { ...NOT_LOADED, build, error: undefined, status: "ready" };
  }
  if (loaded?.key !== query.key) {
    return pendingState(build, query, loaded);
  }
  if (loaded.view === undefined) {
    const { error, hasMinion } = loaded;
    return { ...NOT_LOADED, build: undefined, error, hasMinion, status: "error" };
  }
  return { ...loadedState(build, loaded.view), error: undefined, status: "ready" };
}

function useInspectionFetch(
  query: InspectionQuery | undefined,
  inspectCalcs: InspectCalcs,
): LoadedInspection | undefined {
  const [loaded, setLoaded] = useState<LoadedInspection>();
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (query === undefined) {
        return;
      }
      const result = await loadInspection(inspectCalcs, query);
      if (current) {
        setLoaded((last) => ({
          ...query,
          ...result,
          hasMinion: result.view?.has_minion ?? knownMinion(query, last),
        }));
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [inspectCalcs, query]);
  return loaded;
}

function activeTargetOf(
  stored: StoredSelection | undefined,
  valid: boolean,
): CalcsSkillTarget | undefined {
  if (valid) {
    return stored?.target;
  }
  return undefined;
}

/** The stored target, if the build still has it. Otherwise, it clears the store. */
function useValidTarget(
  { build, targetResetCount = ZERO }: CalcsInspectRequest,
  stored: StoredSelection | undefined,
  setStored: (selection: StoredSelection | undefined) => void,
): CalcsSkillTarget | undefined {
  const valid = isSelectionValid(stored, build, targetResetCount);
  if (stored !== undefined && !valid) {
    setStored(undefined);
  }
  return activeTargetOf(stored, valid);
}

/**
 * Calculates the build for the Calcs tab without changing the build. Responses of
 * older targets or revisions are ignored.
 */
function useCalcsInspect(request: CalcsInspectRequest): CalcsInspectController {
  const { build, buildRevision, cell, inspectCalcs, options, targetResetCount = ZERO } = request;
  const [stored, setStored] = useState<StoredSelection | undefined>(() =>
    createSelection(build, request.initialTarget, targetResetCount),
  );
  const setTarget = useCallback(
    (next?: CalcsSkillTarget) => {
      setStored(createSelection(build, next, targetResetCount));
    },
    [build, targetResetCount],
  );
  const target = useValidTarget(request, stored, setStored) ?? request.fallbackTarget;
  const query = useMemo(
    () => buildInspectionQuery({ build, buildRevision, cell, inspectCalcs, options }, target),
    [build, buildRevision, cell, inspectCalcs, options, target],
  );
  const loaded = useInspectionFetch(query, inspectCalcs);
  return {
    ...useMemo(() => deriveState(build, query, loaded), [build, query, loaded]),
    setTarget,
    target,
  };
}

export { queryTarget, useCalcsInspect };
