import type {
  SharedItemSet,
  SharedItemSetCommands,
} from "../../../backend/build-files/item-sets/types";
import { useEffect, useRef, useState } from "react";
import type { Game } from "../../../backend/types";
import { errorMessage } from "../../../backend/ipc";

type SharedSetQueries = Omit<SharedItemSetCommands, "addSharedItemSet">;
type SharedSetEdit = () => Promise<readonly SharedItemSet[]>;

interface SharedItemSets {
  readonly sets: readonly SharedItemSet[] | undefined;
  readonly error: string | undefined;
  readonly edit: (task: SharedSetEdit) => Promise<boolean>;
}

function useSharedItemSets(
  list: SharedSetQueries["listSharedItemSets"],
  game: Game,
): SharedItemSets {
  const [sets, setSets] = useState<readonly SharedItemSet[]>();
  const [error, setError] = useState<string>();
  const busy = useRef(false);

  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      try {
        const result = await list(game);
        if (live) {
          setSets(result);
        }
      } catch (error_) {
        if (live) {
          setError(errorMessage(error_));
        }
      }
    }
    void load();
    return (): void => {
      live = false;
    };
  }, [game, list]);

  async function edit(task: SharedSetEdit): Promise<boolean> {
    if (busy.current || sets === undefined) {
      return false;
    }
    busy.current = true;
    try {
      setError(undefined);
      setSets(await task());
      return true;
    } catch (error_) {
      setError(errorMessage(error_));
      return false;
    } finally {
      busy.current = false;
    }
  }

  return { edit, error, sets };
}

export { useSharedItemSets };
export type { SharedItemSets, SharedSetQueries };
