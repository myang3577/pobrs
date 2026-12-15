// The pinned row of the Calcs comparison of PoE 2 (upstream `calcsPinnedColData`).

import { useCallback, useEffect, useState } from "react";
import type { CompareCalcRow } from "../calc-rows";

/** Whether `left` is the row `right`. Rows of other sections can have the same label. */
function sameRow(left: CompareCalcRow | undefined, right: CompareCalcRow): boolean {
  return left?.label === right.label && left.cellId === right.cellId;
}

/** The pinned row after a click on `row`: it, or none on a click of the pinned row or no row. */
function nextPinned(
  last: CompareCalcRow | undefined,
  row: CompareCalcRow | undefined,
): CompareCalcRow | undefined {
  if (row?.cellId === undefined || sameRow(last, row)) {
    return undefined;
  }
  return row;
}

/** While a row is pinned, a click on the document unpins it. Returns the cleanup. */
function unpinOnClick(
  pinned: boolean,
  setPinned: (row: CompareCalcRow | undefined) => void,
): (() => void) | undefined {
  if (!pinned) {
    return undefined;
  }
  function unpin(): void {
    setPinned(undefined);
  }
  document.addEventListener("click", unpin);
  return (): void => {
    document.removeEventListener("click", unpin);
  };
}

/**
 * The pinned row of PoE 2. A click pins the row, and a click on it or anywhere else unpins it. A
 * click on a row stops before the document, so only other clicks reach its listener.
 */
function usePinnedRow(
  pinnable: boolean,
): readonly [CompareCalcRow | undefined, (row?: CompareCalcRow) => void] {
  const [pinned, setPinned] = useState<CompareCalcRow>();
  const pinnedNow = pinned !== undefined;
  useEffect(() => unpinOnClick(pinnedNow, setPinned), [pinnedNow]);
  const handlePin = useCallback(
    (row?: CompareCalcRow) => {
      if (!pinnable) {
        return;
      }
      setPinned((last) => nextPinned(last, row));
    },
    [pinnable],
  );
  return [pinned, handlePin];
}

export { sameRow, usePinnedRow };
