// Hook options contain functions and BuildView objects.

import type {
  BuildView,
  CalcSectionView,
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdown,
} from "../../../backend/types";
import { calcsTargetKey, createSelection, isSelectionValid, queryTarget } from "./inspect-target";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { CalcsOptionValues } from "../sections/calcs-options";
import type { CellBreakdownQuery } from "../use-calcs-cell";
import type { StoredSelection } from "./inspect-target";
import { errorMessage } from "../../../backend/ipc";
import { useCellBreakdownFetch } from "../use-calcs-cell";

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
  readonly build: BuildView | undefined;
  readonly sections: readonly CalcSectionView[];
  readonly cellBreakdown: CellBreakdown | undefined;
  readonly hasMinion: boolean;
  readonly status: "error" | "loading" | "ready";
  readonly error: string | undefined;
}

interface CalcsInspectController extends CalcsInspectState {
  readonly target: CalcsSkillTarget | undefined;
  readonly setTarget: (target?: CalcsSkillTarget) => void;
}

interface SectionsQuery {
  readonly key: string;
  readonly skillKey: string;
  readonly targetKey: string;
  readonly target: CalcsSkillTarget;
}

interface LoadedInspection extends SectionsQuery {
  readonly hasMinion: boolean;
  readonly view: CalcsInspectView | undefined;
  readonly error: string | undefined;
}

interface DeriveInput {
  readonly build: BuildView | undefined;
  readonly query: SectionsQuery | undefined;
  readonly loaded: LoadedInspection | undefined;
  readonly cellBreakdown: CellBreakdown | undefined;
}

const ZERO = 0;
const NO_SECTIONS: readonly CalcSectionView[] = [];
const NOT_LOADED = { cellBreakdown: undefined, hasMinion: false, sections: NO_SECTIONS } as const;

async function loadSections(
  inspectCalcs: InspectCalcs,
  query: SectionsQuery,
): Promise<Pick<LoadedInspection, "error" | "view">> {
  try {
    return { error: undefined, view: await inspectCalcs(query.target) };
  } catch (error) {
    return { error: errorMessage(error), view: undefined };
  }
}

function knownMinion(query: SectionsQuery, loaded: LoadedInspection | undefined): boolean {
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

function buildSectionsQuery(
  input: Pick<CalcsInspectRequest, "build" | "buildRevision" | "options">,
  selected: CalcsSkillTarget | undefined,
): SectionsQuery | undefined {
  if (input.build?.evaluated !== true) {
    return undefined;
  }
  const target = queryTarget(selected, input.options);
  const targetKey = calcsTargetKey(target);
  return {
    key: `${targetKey}@${input.buildRevision}`,
    skillKey: calcsTargetKey(selected),
    target,
    targetKey,
  };
}

function buildCellQuery(
  sectionsQuery: SectionsQuery | undefined,
  cell: string | undefined,
): CellBreakdownQuery | undefined {
  if (sectionsQuery === undefined || cell === undefined) {
    return undefined;
  }
  return { cell, key: `${sectionsQuery.key}#${cell}`, target: sectionsQuery.target };
}

function loadedState(
  build: BuildView,
  view: CalcsInspectView,
  cellBreakdown: CellBreakdown | undefined,
): Pick<CalcsInspectState, "build" | "cellBreakdown" | "hasMinion" | "sections"> {
  return {
    build: withInspection(build, view),
    cellBreakdown,
    hasMinion: view.has_minion,
    sections: view.sections,
  };
}

/** What shows until the response of `query`: the last response for the same target. */
function pendingState(
  build: BuildView,
  query: SectionsQuery,
  state: Pick<DeriveInput, "cellBreakdown" | "loaded">,
): CalcsInspectState {
  const { cellBreakdown, loaded } = state;
  const base = {
    ...NOT_LOADED,
    build: undefined,
    error: undefined,
    hasMinion: knownMinion(query, loaded),
    status: "loading",
  } as const;
  if (loaded?.view !== undefined && loaded.targetKey === query.targetKey) {
    return { ...base, ...loadedState(build, loaded.view, cellBreakdown) };
  }
  if (Object.keys(query.target).length === ZERO) {
    return { ...base, build };
  }
  return base;
}

function deriveState({ build, cellBreakdown, loaded, query }: DeriveInput): CalcsInspectState {
  if (build === undefined || query === undefined) {
    return { ...NOT_LOADED, build, error: undefined, status: "ready" };
  }
  if (loaded?.key !== query.key) {
    return pendingState(build, query, { cellBreakdown, loaded });
  }
  if (loaded.view === undefined) {
    const { error, hasMinion } = loaded;
    return { ...NOT_LOADED, build: undefined, error, hasMinion, status: "error" };
  }
  return { ...loadedState(build, loaded.view, cellBreakdown), error: undefined, status: "ready" };
}

function useSectionsFetch(
  query: SectionsQuery | undefined,
  inspectCalcs: InspectCalcs,
): LoadedInspection | undefined {
  const [loaded, setLoaded] = useState<LoadedInspection>();
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (query === undefined) {
        return;
      }
      const result = await loadSections(inspectCalcs, query);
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

function useValidTarget(
  { build, targetResetCount = ZERO }: CalcsInspectRequest,
  stored: StoredSelection | undefined,
  setStored: (selection: StoredSelection | undefined) => void,
): CalcsSkillTarget | undefined {
  const valid = isSelectionValid(stored, build, targetResetCount);
  if (stored !== undefined && !valid) {
    setStored(undefined);
  }
  if (valid) {
    return stored?.target;
  }
  return undefined;
}

/**
 * Calculates the build for the Calcs tab without changing the build. Sections fetch only on
 * target or revision changes; cell breakdowns fetch separately so hover never replaces sections.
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
  const sectionsQuery = useMemo(
    () => buildSectionsQuery({ build, buildRevision, options }, target),
    [build, buildRevision, options, target],
  );
  const cellQuery = useMemo(() => buildCellQuery(sectionsQuery, cell), [cell, sectionsQuery]);
  const loaded = useSectionsFetch(sectionsQuery, inspectCalcs);
  const cellBreakdown = useCellBreakdownFetch(cellQuery, inspectCalcs);
  return {
    ...useMemo(
      () => deriveState({ build, cellBreakdown, loaded, query: sectionsQuery }),
      [build, cellBreakdown, loaded, sectionsQuery],
    ),
    setTarget,
    target,
  };
}

export { useCalcsInspect };
