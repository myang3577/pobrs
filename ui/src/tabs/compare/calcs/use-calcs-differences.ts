// The Calcs rows whose values match but whose modifiers or breakdowns differ. Upstream's
// "Show only differences" keeps them.

import { useEffect, useState } from "react";
import type { CalcsSkillTarget } from "../../../backend/types";
import type { SideCalcs } from "./header/use-side-calcs";
import { calcsTargetKey } from "../../calcs/inspect/inspect-target";
import { errorMessage } from "../../../backend/ipc";

type FetchDifferences = (
  primary: CalcsSkillTarget,
  compared: CalcsSkillTarget,
) => Promise<readonly string[]>;

interface LoadedDifferences {
  readonly key: string;
  readonly cells: ReadonlySet<string>;
  readonly error: string | undefined;
}

interface CalcsDifferences {
  /** Cells whose breakdowns differ. `undefined` shows every row. */
  readonly differing: ReadonlySet<string> | undefined;
  readonly error: string | undefined;
  /** Whether the answer for the current builds and skills has not come yet. */
  readonly loading: boolean;
}

const NONE: ReadonlySet<string> = new Set();

function sideKey(side: SideCalcs): string {
  return `${calcsTargetKey(side.query)}@${side.revision}`;
}

/**
 * The cells whose breakdowns differ between the two sides, while `enabled`. Until the answer for
 * the current builds and skills, it keeps the last answer.
 */
function useCalcsDifferences(
  enabled: boolean,
  [primary, compared]: readonly [SideCalcs, SideCalcs],
  fetchDifferences: FetchDifferences,
): CalcsDifferences {
  const [loaded, setLoaded] = useState<LoadedDifferences>();
  const key = `${sideKey(primary)}|${sideKey(compared)}`;
  const { query: primaryQuery } = primary;
  const { query: comparedQuery } = compared;
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (!enabled) {
        return;
      }
      try {
        const cells = await fetchDifferences(primaryQuery, comparedQuery);
        if (current) {
          setLoaded({ cells: new Set(cells), error: undefined, key });
        }
      } catch (error) {
        if (current) {
          setLoaded({ cells: NONE, error: errorMessage(error), key });
        }
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [comparedQuery, enabled, fetchDifferences, key, primaryQuery]);
  if (!enabled) {
    return { differing: undefined, error: undefined, loading: false };
  }
  return { differing: loaded?.cells ?? NONE, error: loaded?.error, loading: loaded?.key !== key };
}

export { useCalcsDifferences };
