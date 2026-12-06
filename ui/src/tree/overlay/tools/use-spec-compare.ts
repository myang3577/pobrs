// Fallback spec index reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type { NamedSetSummary, TreeSpecDiff } from "../../../backend/types";
import { useEffect, useMemo, useState } from "react";
import type { SpecCompareOverlay } from "../../draw/refund";
import { errorMessage } from "../../../backend/ipc";

type CompareTreeSpecsFn = (baseSpecIndex: number, targetSpecIndex: number) => Promise<TreeSpecDiff>;

interface SpecCompareSelection {
  readonly activeSpec: number;
  readonly buildGeneration: number;
  readonly targetSpec: number | undefined;
}

interface SpecCompareFetched {
  readonly key: string;
  readonly diff: TreeSpecDiff | undefined;
  readonly error: string;
}

interface UseSpecCompareInput {
  readonly activeSpec: number;
  readonly sets: readonly NamedSetSummary[];
  readonly buildGeneration: number;
  readonly buildRevision: number;
  readonly compareTreeSpecs: CompareTreeSpecsFn | undefined;
}

interface SpecCompareState {
  readonly targetSpec: number | undefined;
  readonly setTargetSpec: (specId: number | undefined) => void;
  readonly diff: TreeSpecDiff | undefined;
  readonly overlay: SpecCompareOverlay | undefined;
  readonly loading: boolean;
  readonly error: string;
}

function resolveValidTarget(
  selection: SpecCompareSelection,
  context: Pick<UseSpecCompareInput, "activeSpec" | "buildGeneration" | "sets">,
): number | undefined {
  const sameContext =
    selection.activeSpec === context.activeSpec &&
    selection.buildGeneration === context.buildGeneration;
  if (
    !sameContext ||
    selection.targetSpec === undefined ||
    selection.targetSpec === context.activeSpec
  ) {
    return undefined;
  }
  if (!context.sets.some((spec) => spec.id === selection.targetSpec)) {
    return undefined;
  }
  return selection.targetSpec;
}

async function fetchSpecDiff(
  compareTreeSpecs: CompareTreeSpecsFn,
  pair: { readonly base: number; readonly target: number },
  key: string,
): Promise<SpecCompareFetched> {
  try {
    return { diff: await compareTreeSpecs(pair.base, pair.target), error: "", key };
  } catch (error) {
    return { diff: undefined, error: errorMessage(error), key };
  }
}

function resolveFetchedState(
  validTarget: number | undefined,
  key: string,
  fetched: SpecCompareFetched | undefined,
): Pick<SpecCompareState, "diff" | "error" | "loading"> {
  if (validTarget === undefined) {
    return { diff: undefined, error: "", loading: false };
  }
  if (fetched === undefined || fetched.key !== key) {
    return { diff: undefined, error: "", loading: true };
  }
  return { diff: fetched.diff, error: fetched.error, loading: false };
}

/**
 * Manages optional tree spec comparison state. Automatically clears the selected comparison spec
 * when the active spec changes, the build changes, or the compared spec is deleted.
 */
function useSpecCompare(input: UseSpecCompareInput): SpecCompareState {
  const { activeSpec, buildGeneration, buildRevision, compareTreeSpecs, sets } = input;
  const [selection, setSelection] = useState<SpecCompareSelection>({
    activeSpec,
    buildGeneration,
    targetSpec: undefined,
  });
  const [fetched, setFetched] = useState<SpecCompareFetched>();
  const validTarget = resolveValidTarget(selection, { activeSpec, buildGeneration, sets });
  const key = JSON.stringify([activeSpec, validTarget ?? 0, buildGeneration, buildRevision]);

  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      if (validTarget === undefined || compareTreeSpecs === undefined) {
        return;
      }
      const next = await fetchSpecDiff(
        compareTreeSpecs,
        { base: activeSpec, target: validTarget },
        key,
      );
      if (live) {
        setFetched(next);
      }
    }
    if (validTarget !== undefined && compareTreeSpecs !== undefined) {
      void load();
    }
    return (): void => {
      live = false;
    };
  }, [activeSpec, compareTreeSpecs, key, validTarget]);

  const status = resolveFetchedState(validTarget, key, fetched);
  const overlay = useMemo((): SpecCompareOverlay | undefined => {
    if (status.diff === undefined) {
      return undefined;
    }
    return {
      addedNodes: new Set(status.diff.added_nodes),
      removedNodes: new Set(status.diff.removed_nodes),
    };
  }, [status.diff]);

  return {
    ...status,
    overlay,
    setTargetSpec: (targetSpec) => {
      setSelection({ activeSpec, buildGeneration, targetSpec });
    },
    targetSpec: validTarget,
  };
}

export { useSpecCompare };
export type { CompareTreeSpecsFn, SpecCompareState };
