import { createContext, useContext } from "react";

/** Whether item and passive tree hover previews show stat diffs, like PoB's `Ctrl+D`. */
interface DiffVisibility {
  readonly showDiffs: boolean;
  readonly toggleShowDiffs: () => void;
}

const ALWAYS_SHOWN: DiffVisibility = {
  showDiffs: true,
  toggleShowDiffs: () => {
    // Without a provider, diffs always show.
  },
};

const DiffVisibilityContext = createContext<DiffVisibility>(ALWAYS_SHOWN);

/** The diff visibility and its toggle. */
function useDiffVisibility(): DiffVisibility {
  return useContext(DiffVisibilityContext);
}

/** Whether hover previews show stat diffs. */
function useShowDiffs(): boolean {
  return useDiffVisibility().showDiffs;
}

/** The diff, or `undefined` while diffs are hidden. */
function useShownDiff<Diff>(diff: Diff | undefined): Diff | undefined {
  if (!useShowDiffs()) {
    return undefined;
  }
  return diff;
}

export { DiffVisibilityContext, useDiffVisibility, useShowDiffs, useShownDiff };
