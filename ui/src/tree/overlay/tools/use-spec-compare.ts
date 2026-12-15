import type { TreeSpecDiff, TreeSpecSummary } from "../../../backend/types";
import { useEffect, useMemo, useState } from "react";
import type { SpecCompareOverlay } from "../../draw/refund";

type CompareTreeSpecsFn = (baseSpecIndex: number, targetSpecIndex: number) => Promise<TreeSpecDiff>;

/** The first spec, which upstream `TreeTab` compares until the user picks another. */
const FIRST_SPEC = 1;
/** The pair key of no compared spec. */
const NO_TARGET = 0;

/** The compare check box and drop-down of one build. Another build starts unchecked. */
interface SpecCompareSelection {
  readonly buildGeneration: number;
  readonly comparing: boolean;
  readonly compareSpec: number;
}

interface SpecCompareFetched {
  /** Spec pair and spec list of the diff. A pending refetch of the same pair keeps the diff. */
  readonly pairKey: string;
  readonly key: string;
  readonly diff: TreeSpecDiff | undefined;
}

interface UseSpecCompareInput {
  readonly activeSpec: number;
  readonly sets: readonly TreeSpecSummary[];
  readonly buildGeneration: number;
  readonly buildRevision: number;
  readonly compareTreeSpecs: CompareTreeSpecsFn | undefined;
  /** A diff to draw in place of the diff of the compared spec. */
  readonly externalDiff?: TreeSpecDiff | undefined;
}

/** The "Compare:" check box and drop-down of upstream `TreeTab`, and the overlay they draw. */
interface SpecCompareState {
  readonly comparing: boolean;
  readonly setComparing: (comparing: boolean) => void;
  /** 1-based position of the compared spec. */
  readonly compareSpec: number;
  readonly setCompareSpec: (specId: number) => void;
  readonly overlay: SpecCompareOverlay | undefined;
}

function specListOf(sets: readonly TreeSpecSummary[]): string {
  return JSON.stringify(sets.map((spec) => spec.title));
}

/** Like upstream `SetCompareSpec`, a position past the last spec compares the last spec. */
function clampedSpec(compareSpec: number, sets: readonly TreeSpecSummary[]): number {
  return Math.max(FIRST_SPEC, Math.min(compareSpec, sets.length));
}

/** The stored selection of this build. Another build starts unchecked with the first spec. */
function currentSelection(
  stored: SpecCompareSelection,
  buildGeneration: number,
  sets: readonly TreeSpecSummary[],
): SpecCompareSelection {
  if (stored.buildGeneration !== buildGeneration) {
    return { buildGeneration, compareSpec: FIRST_SPEC, comparing: false };
  }
  return { ...stored, compareSpec: clampedSpec(stored.compareSpec, sets) };
}

/** The spec to compare with the active spec. A spec compared with itself shows no difference. */
function compareTarget(
  selection: Pick<SpecCompareSelection, "compareSpec" | "comparing">,
  activeSpec: number,
): number | undefined {
  if (!selection.comparing || selection.compareSpec === activeSpec) {
    return undefined;
  }
  return selection.compareSpec;
}

async function fetchSpecDiff(
  compareTreeSpecs: CompareTreeSpecsFn,
  pair: { readonly base: number; readonly target: number },
  keys: Pick<SpecCompareFetched, "key" | "pairKey">,
): Promise<SpecCompareFetched> {
  try {
    return { ...keys, diff: await compareTreeSpecs(pair.base, pair.target) };
  } catch {
    // Upstream draws no comparison it cannot make.
    return { ...keys, diff: undefined };
  }
}

/** While a refetch of the same spec pair is pending, keeps its last diff on screen. */
function resolveDiff(
  target: number | undefined,
  keys: Pick<SpecCompareFetched, "key" | "pairKey">,
  fetched: SpecCompareFetched | undefined,
): TreeSpecDiff | undefined {
  if (target === undefined || fetched === undefined) {
    return undefined;
  }
  if (fetched.key === keys.key || fetched.pairKey === keys.pairKey) {
    return fetched.diff;
  }
  return undefined;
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

/** The mastery effects of the compared spec that differ from the active spec. */
function comparedMasteriesOf(diff: TreeSpecDiff): ReadonlyMap<number, number> {
  return new Map([
    ...diff.added_masteries,
    ...diff.changed_masteries.map((change) => [change.node_id, change.to_effect] as const),
  ]);
}

function overlayOf(diff: TreeSpecDiff | undefined): SpecCompareOverlay | undefined {
  if (diff === undefined) {
    return undefined;
  }
  return {
    addedNodes: new Set(diff.added_nodes),
    changedNodes: changedNodesOf(diff),
    comparedMasteries: comparedMasteriesOf(diff),
    movedNodes: movedNodesOf(diff),
    removedNodes: new Set(diff.removed_nodes),
  };
}

/** Fetches the diff of `base` and `target`, ignoring responses of an outdated `key`. */
function useSpecDiff(
  compareTreeSpecs: CompareTreeSpecsFn | undefined,
  request: Pick<SpecCompareFetched, "key" | "pairKey"> & {
    readonly base: number;
    readonly target: number | undefined;
  },
): TreeSpecDiff | undefined {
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

  return resolveDiff(target, { key, pairKey }, fetched);
}

/**
 * The spec compare of upstream `TreeTab`: while "Compare:" is checked, the tree draws what the
 * compared spec changes. Another build starts unchecked with the first spec.
 */
function useSpecCompare(input: UseSpecCompareInput): SpecCompareState {
  const { activeSpec, buildGeneration, buildRevision, compareTreeSpecs, externalDiff, sets } =
    input;
  const [stored, setStored] = useState<SpecCompareSelection>({
    buildGeneration,
    compareSpec: FIRST_SPEC,
    comparing: false,
  });
  const selection = currentSelection(stored, buildGeneration, sets);
  const target = compareTarget(selection, activeSpec);
  const pairKey = JSON.stringify([
    activeSpec,
    target ?? NO_TARGET,
    buildGeneration,
    specListOf(sets),
  ]);
  const diff = useSpecDiff(compareTreeSpecs, {
    base: activeSpec,
    key: JSON.stringify([pairKey, buildRevision]),
    pairKey,
    target,
  });
  const drawn = externalDiff ?? diff;
  const overlay = useMemo(() => overlayOf(drawn), [drawn]);

  return {
    compareSpec: selection.compareSpec,
    comparing: selection.comparing,
    overlay,
    setCompareSpec: (compareSpec) => {
      setStored({ ...selection, compareSpec });
    },
    setComparing: (comparing) => {
      setStored({ ...selection, comparing });
    },
  };
}

export { useSpecCompare };
export type { CompareTreeSpecsFn, SpecCompareState };
