// Fallback spec index reads clearer as a literal.
/* oxlint-disable eslint/no-magic-numbers */

import type { NamedSetSummary, TreeGraphView, TreeSpecDiff } from "../../../backend/types";
import { useEffect, useMemo, useState } from "react";
import type { SpecCompareOverlay } from "../../draw/refund";
import { errorMessage } from "../../../backend/ipc";

type CompareTreeSpecsFn = (baseSpecIndex: number, targetSpecIndex: number) => Promise<TreeSpecDiff>;

/**
 * Spec IDs are 1-based positions, so deleting or inserting a spec gives other specs new IDs. A
 * selection belongs to one ordered spec list, and a change to that list clears it.
 */
interface SpecCompareSelection {
  readonly activeSpec: number;
  readonly buildGeneration: number;
  readonly specList: string;
  readonly targetSpec: number | undefined;
}

interface SpecCompareFetched {
  /** Spec pair and spec list of the diff. A pending refetch of the same pair keeps the diff. */
  readonly pairKey: string;
  readonly key: string;
  readonly diff: TreeSpecDiff | undefined;
  readonly error: string;
}

interface UseSpecCompareInput {
  readonly activeSpec: number;
  readonly sets: readonly NamedSetSummary[];
  readonly buildGeneration: number;
  readonly buildRevision: number;
  /** Passive tree graph of the active spec, including its mounted cluster nodes. */
  readonly tree: TreeGraphView | undefined;
  readonly compareTreeSpecs: CompareTreeSpecsFn | undefined;
  /** A diff to draw in place of the diff of the selected spec. */
  readonly externalDiff?: TreeSpecDiff | undefined;
}

interface SpecCompareState {
  readonly targetSpec: number | undefined;
  readonly setTargetSpec: (specId: number | undefined) => void;
  readonly diff: TreeSpecDiff | undefined;
  readonly overlay: SpecCompareOverlay | undefined;
  /** Added nodes that the active tree does not draw, such as unmounted cluster nodes. */
  readonly offGraphAdded: number;
  readonly loading: boolean;
  readonly error: string;
}

function specListOf(sets: readonly NamedSetSummary[]): string {
  return JSON.stringify(sets.map((spec) => spec.title));
}

function resolveValidTarget(
  selection: SpecCompareSelection,
  context: Pick<UseSpecCompareInput, "activeSpec" | "buildGeneration" | "sets">,
): number | undefined {
  const sameContext =
    selection.activeSpec === context.activeSpec &&
    selection.buildGeneration === context.buildGeneration &&
    selection.specList === specListOf(context.sets);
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
  keys: Pick<SpecCompareFetched, "key" | "pairKey">,
): Promise<SpecCompareFetched> {
  try {
    return { ...keys, diff: await compareTreeSpecs(pair.base, pair.target), error: "" };
  } catch (error) {
    return { ...keys, diff: undefined, error: errorMessage(error) };
  }
}

function samePairDiff(
  fetched: SpecCompareFetched | undefined,
  pairKey: string,
): TreeSpecDiff | undefined {
  if (fetched?.pairKey !== pairKey) {
    return undefined;
  }
  return fetched.diff;
}

/** While a refetch of the same spec pair is pending, keeps its last diff on screen. */
function resolveFetchedState(
  validTarget: number | undefined,
  keys: Pick<SpecCompareFetched, "key" | "pairKey">,
  fetched: SpecCompareFetched | undefined,
): Pick<SpecCompareState, "diff" | "error" | "loading"> {
  if (validTarget === undefined) {
    return { diff: undefined, error: "", loading: false };
  }
  if (fetched === undefined || fetched.key !== keys.key) {
    return { diff: samePairDiff(fetched, keys.pairKey), error: "", loading: true };
  }
  return { diff: fetched.diff, error: fetched.error, loading: false };
}

function countOffGraph(nodes: readonly number[], tree: TreeGraphView | undefined): number {
  if (tree === undefined) {
    return 0;
  }
  const ids = new Set(tree.nodes.map((node) => node.id));
  return nodes.filter((id) => !ids.has(id)).length;
}

/** Nodes that both specs allocate, but in another weapon set or with another choice. */
function movedNodesOf(diff: TreeSpecDiff): ReadonlySet<number> {
  const changed = new Set([...diff.added_nodes, ...diff.removed_nodes]);
  const inSets = diff.weapon_set_diffs.flatMap((set) => [...set.added_nodes, ...set.removed_nodes]);
  return new Set([...inSets, ...diff.changed_overrides].filter((id) => !changed.has(id)));
}

/** Nodes that both specs allocate, with another mastery effect or another jewel. */
function changedNodesOf(diff: TreeSpecDiff): ReadonlySet<number> {
  return new Set([
    ...diff.changed_masteries.map((change) => change.node_id),
    ...diff.changed_jewels,
  ]);
}

function overlayOf(
  diff: TreeSpecDiff | undefined,
  tree: TreeGraphView | undefined,
): Pick<SpecCompareState, "offGraphAdded" | "overlay"> {
  if (diff === undefined) {
    return { offGraphAdded: 0, overlay: undefined };
  }
  return {
    offGraphAdded: countOffGraph(diff.added_nodes, tree),
    overlay: {
      addedNodes: new Set(diff.added_nodes),
      changedNodes: changedNodesOf(diff),
      movedNodes: movedNodesOf(diff),
      removedNodes: new Set(diff.removed_nodes),
    },
  };
}

/** Fetches the diff of `base` and `target`, ignoring responses of an outdated `key`. */
function useSpecDiff(
  compareTreeSpecs: CompareTreeSpecsFn | undefined,
  request: Pick<SpecCompareFetched, "key" | "pairKey"> & {
    readonly base: number;
    readonly target: number | undefined;
  },
): Pick<SpecCompareState, "diff" | "error" | "loading"> {
  const { base, key, pairKey, target } = request;
  const [fetched, setFetched] = useState<SpecCompareFetched>();

  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      if (target === undefined || compareTreeSpecs === undefined) {
        return;
      }
      const next = await fetchSpecDiff(compareTreeSpecs, { base, target }, { key, pairKey });
      if (live) {
        setFetched(next);
      }
    }
    if (target !== undefined && compareTreeSpecs !== undefined) {
      void load();
    }
    return (): void => {
      live = false;
    };
  }, [base, compareTreeSpecs, key, pairKey, target]);

  return resolveFetchedState(target, { key, pairKey }, fetched);
}

/**
 * Manages optional tree spec comparison state. Automatically clears the selected comparison spec
 * when the active spec changes, the build changes, or a spec is added, deleted, or renamed.
 */
function useSpecCompare(input: UseSpecCompareInput): SpecCompareState {
  const { activeSpec, buildGeneration, buildRevision, compareTreeSpecs, externalDiff, sets, tree } =
    input;
  const specList = specListOf(sets);
  const [selection, setSelection] = useState<SpecCompareSelection>({
    activeSpec,
    buildGeneration,
    specList,
    targetSpec: undefined,
  });
  const validTarget = resolveValidTarget(selection, { activeSpec, buildGeneration, sets });
  const pairKey = JSON.stringify([activeSpec, validTarget ?? 0, buildGeneration, specList]);
  const status = useSpecDiff(compareTreeSpecs, {
    base: activeSpec,
    key: JSON.stringify([pairKey, buildRevision]),
    pairKey,
    target: validTarget,
  });
  const drawn = externalDiff ?? status.diff;
  const view = useMemo(() => overlayOf(drawn, tree), [drawn, tree]);

  return {
    ...status,
    ...view,
    setTargetSpec: (targetSpec) => {
      setSelection({ activeSpec, buildGeneration, specList, targetSpec });
    },
    targetSpec: validTarget,
  };
}

export { useSpecCompare };
export type { CompareTreeSpecsFn, SpecCompareState };
