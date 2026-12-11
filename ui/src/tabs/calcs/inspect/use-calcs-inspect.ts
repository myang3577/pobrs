// Hook options contain functions and BuildView objects.

import type { BuildView, CalcsInspectView, CalcsSkillTarget } from "../../../backend/types";
import { calcsTargetKey, createSelection, isSelectionValid } from "./inspect-target";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { StoredSelection } from "./inspect-target";
import { errorMessage } from "../../../backend/ipc";

/** Backend query that calculates the build with another main skill. */
type InspectCalcs = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;

interface CalcsInspectRequest {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly inspectCalcs: InspectCalcs;
  /** Increments when external navigation resets the selection back to Main Skill. */
  readonly targetResetCount?: number | undefined;
}

interface CalcsInspectState {
  /** The build with the stats of the selected skill. */
  readonly build: BuildView | undefined;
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
  readonly targetKey: string;
  readonly target: CalcsSkillTarget;
}

interface LoadedInspection {
  readonly key: string;
  readonly targetKey: string;
  readonly view: CalcsInspectView | undefined;
  readonly error: string | undefined;
}

const ZERO = 0;

async function loadInspection(
  inspectCalcs: InspectCalcs,
  query: InspectionQuery,
): Promise<LoadedInspection> {
  try {
    return {
      error: undefined,
      key: query.key,
      targetKey: query.targetKey,
      view: await inspectCalcs(query.target),
    };
  } catch (error) {
    return {
      error: errorMessage(error),
      key: query.key,
      targetKey: query.targetKey,
      view: undefined,
    };
  }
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

function buildInspectionQuery(
  build: BuildView | undefined,
  buildRevision: number,
  target: CalcsSkillTarget | undefined,
): InspectionQuery | undefined {
  if (target === undefined || build?.evaluated !== true) {
    return undefined;
  }
  const targetKey = calcsTargetKey(target);
  return { key: `${targetKey}@${buildRevision}`, target, targetKey };
}

function pendingBuildForTarget(
  build: BuildView,
  targetKey: string,
  loaded: LoadedInspection | undefined,
): BuildView | undefined {
  if (loaded?.view !== undefined && loaded.targetKey === targetKey) {
    return withInspection(build, loaded.view);
  }
  return undefined;
}

function deriveState(
  build: BuildView | undefined,
  query: InspectionQuery | undefined,
  loaded: LoadedInspection | undefined,
): CalcsInspectState {
  if (build === undefined || query === undefined) {
    return { build, error: undefined, status: "ready" };
  }
  if (loaded?.key !== query.key) {
    // Keep previous cards visible only when refreshing the same target on a build edit.
    return {
      build: pendingBuildForTarget(build, query.targetKey, loaded),
      error: undefined,
      status: "loading",
    };
  }
  if (loaded.view === undefined) {
    return { build: undefined, error: loaded.error, status: "error" };
  }
  return { build: withInspection(build, loaded.view), error: undefined, status: "ready" };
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
        setLoaded(result);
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

/**
 * Calculates the build with the main skill of `target` without changing the build. Responses of
 * older targets or revisions are ignored.
 */
function useCalcsInspect({
  build,
  buildRevision,
  inspectCalcs,
  targetResetCount = ZERO,
}: CalcsInspectRequest): CalcsInspectController {
  const [stored, setStored] = useState<StoredSelection>();
  const setTarget = useCallback(
    (next?: CalcsSkillTarget) => {
      setStored(createSelection(build, next, targetResetCount));
    },
    [build, targetResetCount],
  );
  const valid = isSelectionValid(stored, build, targetResetCount);
  if (stored !== undefined && !valid) {
    setStored(undefined);
  }
  const target = activeTargetOf(stored, valid);
  const query = useMemo(
    () => buildInspectionQuery(build, buildRevision, target),
    [build, buildRevision, target],
  );
  const loaded = useInspectionFetch(query, inspectCalcs);
  const state = useMemo(() => deriveState(build, query, loaded), [build, query, loaded]);
  return { ...state, setTarget, target };
}

export { useCalcsInspect };
