import { useEffect, useState } from "react";
import type { GroupGemStates } from "../../../backend/types";

type LoadGemStates = (groupIndex: number) => Promise<GroupGemStates>;

interface Loaded {
  readonly key: string;
  readonly states: GroupGemStates | undefined;
}

/** The states, or `undefined` when they fail to load. */
async function statesOrNone(
  source: LoadGemStates,
  groupIndex: number,
): Promise<GroupGemStates | undefined> {
  try {
    return await source(groupIndex);
  } catch {
    // Without the states, the group has no explosion sources and no highlight.
    return undefined;
  }
}

/**
 * The gem states of the selected group, for its source note and the support highlight. A new
 * build revision loads them again. They are `undefined` while they load or when the load fails.
 */
function useGroupGemStates(
  load: LoadGemStates | undefined,
  groupIndex: number,
  revision: number,
): GroupGemStates | undefined {
  const key = `${revision}:${groupIndex}`;
  const [loaded, setLoaded] = useState<Loaded>();
  useEffect(() => {
    let live = true;
    async function fetchStates(source: LoadGemStates): Promise<void> {
      const states = await statesOrNone(source, groupIndex);
      if (live) {
        setLoaded({ key, states });
      }
    }
    if (load !== undefined) {
      void fetchStates(load);
    }
    return (): void => {
      live = false;
    };
  }, [groupIndex, key, load]);
  if (loaded?.key !== key) {
    return undefined;
  }
  return loaded.states;
}

export { useGroupGemStates };
export type { LoadGemStates };
