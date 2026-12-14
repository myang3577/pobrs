// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import "./timeless.css";

import { FinderColumns } from "./columns/FinderColumns";
import { FinderPanes } from "./FinderPanes";
import type { JSX } from "react";
import { Modal } from "../Modal";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { useFinder } from "./use-finder";

/**
 * Upstream's `Find a Timeless Jewel` popup (`TreeTab:FindTimelessJewel`): the ascendancy outcome
 * and the protected passives on the left, the search options in the middle, the Devotion
 * modifiers on the right, the search lists and the results under them, and Search, Reset, and
 * Cancel at the bottom. The trade controls are network features that `pobrs` defers.
 */
function TimelessFinderModal({
  actions,
  onClose,
}: {
  readonly actions: TimelessFinderActions;
  readonly onClose: () => void;
}): JSX.Element {
  const finder = useFinder(actions);
  const { operation, selection } = finder;
  const { request } = selection;
  const alert = selection.error ?? operation.error;
  return (
    <Modal title="Find a Timeless Jewel" onClose={onClose} closeButton={false}>
      {alert !== undefined && (
        <p role="alert" className="banner error">
          {alert}
        </p>
      )}
      {selection.pending && <p role="status">Loading jewel catalog…</p>}
      {selection.conqueror?.lut_available === false && (
        <p role="status">Lookup table missing for {selection.jewel?.name}.</p>
      )}
      <fieldset className="timeless-form" disabled={operation.pending !== undefined}>
        <FinderColumns finder={finder} />
        <FinderPanes finder={finder} />
      </fieldset>
      <div className="timeless-actions">
        <button
          type="button"
          disabled={request === undefined || operation.pending !== undefined}
          onClick={() => {
            if (request !== undefined) {
              operation.search(request);
            }
          }}
        >
          Search
        </button>
        <button
          type="button"
          onClick={() => {
            selection.reset();
            operation.clear();
          }}
        >
          Reset
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { TimelessFinderModal };
