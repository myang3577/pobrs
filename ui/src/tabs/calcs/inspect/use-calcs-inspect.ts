// Hook options contain functions and BuildView objects.

import type { BuildView, CalcsInspectView, CalcsSkillTarget } from "../../../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

/** Backend query that calculates the build with another main skill. */
type InspectCalcs = (target: CalcsSkillTarget) => Promise<CalcsInspectView>;

interface CalcsInspectRequest {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly inspectCalcs: InspectCalcs;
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

interface LoadedInspection {
  readonly key: string;
  readonly view: CalcsInspectView | undefined;
  readonly error: string | undefined;
}

function inspectionKey(target: CalcsSkillTarget, buildRevision: number): string {
  return `${JSON.stringify(target)}@${buildRevision}`;
}

async function loadInspection(
  inspectCalcs: InspectCalcs,
  target: CalcsSkillTarget,
  key: string,
): Promise<LoadedInspection> {
  try {
    return { error: undefined, key, view: await inspectCalcs(target) };
  } catch (error) {
    return { error: errorMessage(error), key, view: undefined };
  }
}

function withInspection(build: BuildView, view: CalcsInspectView): BuildView {
  return {
    ...build,
    flags: view.flags,
    full_dps_skills: view.full_dps_skills,
    non_finite_stats: view.non_finite_stats,
    stats: view.stats,
    strings: view.strings,
    warnings: view.warnings,
  };
}

/** The target, or `undefined` when its skill group no longer exists after an edit. */
function existingTarget(
  target: CalcsSkillTarget | undefined,
  build: BuildView | undefined,
): CalcsSkillTarget | undefined {
  const groupIndex = target?.group_index;
  if (groupIndex === undefined || build?.skills[groupIndex] === undefined) {
    return undefined;
  }
  return target;
}

function lastInspected(build: BuildView, loaded: LoadedInspection | undefined): BuildView {
  if (loaded?.view === undefined) {
    return build;
  }
  return withInspection(build, loaded.view);
}

/** The inspection key, or `undefined` when the tab shows the main skill. */
function requestKey(
  build: BuildView | undefined,
  buildRevision: number,
  target: CalcsSkillTarget | undefined,
): string | undefined {
  if (target === undefined || build?.evaluated !== true) {
    return undefined;
  }
  return inspectionKey(target, buildRevision);
}

function deriveState(
  build: BuildView | undefined,
  key: string | undefined,
  loaded: LoadedInspection | undefined,
): CalcsInspectState {
  if (build === undefined || key === undefined) {
    return { build, error: undefined, status: "ready" };
  }
  if (loaded?.key !== key) {
    // Keep the last calculated skill visible until the new one arrives.
    return { build: lastInspected(build, loaded), error: undefined, status: "loading" };
  }
  if (loaded.view === undefined) {
    return { build, error: loaded.error, status: "error" };
  }
  return { build: withInspection(build, loaded.view), error: undefined, status: "ready" };
}

/**
 * Calculates the build with the main skill of `target` without changing the build. Responses of
 * older targets or revisions are ignored.
 */
function useCalcsInspect({
  build,
  buildRevision,
  inspectCalcs,
}: CalcsInspectRequest): CalcsInspectController {
  const [selectedTarget, setSelectedTarget] = useState<CalcsSkillTarget>();
  const setTarget = useCallback((next?: CalcsSkillTarget) => {
    setSelectedTarget(next);
  }, []);
  const target = useMemo(() => existingTarget(selectedTarget, build), [selectedTarget, build]);
  const [loaded, setLoaded] = useState<LoadedInspection>();
  const key = requestKey(build, buildRevision, target);
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (target === undefined || key === undefined) {
        return;
      }
      const result = await loadInspection(inspectCalcs, target, key);
      if (current) {
        setLoaded(result);
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [inspectCalcs, key, target]);
  const state = useMemo(() => deriveState(build, key, loaded), [build, key, loaded]);
  return { ...state, setTarget, target };
}

export { useCalcsInspect };
