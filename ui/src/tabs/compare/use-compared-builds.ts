// The compared builds of the Compare tab. They load again after each change of the active build,
// Because the diff of the shown build is relative to it.

import { useCallback, useEffect, useState } from "react";
import type { ComparedBuilds } from "../../backend/types";
import type { Workbench } from "../../state/use-workbench";
import { errorMessage } from "../../backend/ipc";

interface ComparedBuildsState {
  /** `undefined` until the first load. */
  readonly view: ComparedBuilds | undefined;
  /** Message of the last failed action. Empty when none failed. */
  readonly error: string;
  /** Runs a command that changes the compared builds and shows its result. */
  readonly run: (action: () => Promise<ComparedBuilds>) => Promise<boolean>;
  /** Shows the result of a command that already ran. */
  readonly show: (next: ComparedBuilds) => void;
}

/** Loads the compared builds again after `revision` changes. */
function useComparedBuilds(compare: Workbench["compare"], revision: number): ComparedBuildsState {
  const [view, setView] = useState<ComparedBuilds>();
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      try {
        const next = await compare.getCompareView();
        if (current) {
          setView(next);
          setError("");
        }
      } catch (error_) {
        if (current) {
          setError(errorMessage(error_));
        }
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [compare, revision]);

  const run = useCallback(async (action: () => Promise<ComparedBuilds>): Promise<boolean> => {
    try {
      setView(await action());
      setError("");
      return true;
    } catch (error_) {
      setError(errorMessage(error_));
      return false;
    }
  }, []);

  const show = useCallback((next: ComparedBuilds): void => {
    setView(next);
    setError("");
  }, []);

  return { error, run, show, view };
}

export { useComparedBuilds };
