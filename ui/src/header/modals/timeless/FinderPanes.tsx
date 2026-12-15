// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Finder } from "./use-finder";
import type { JSX } from "react";
import { TimelessResults } from "./results/TimelessResults";
import { TimelessSearchLists } from "./TimelessSearchLists";
import { seedApplication } from "./results/use-timeless-search";

/** The two panes under the columns: the search lists and the results. */
function FinderPanes({ finder }: { readonly finder: Finder }): JSX.Element {
  const { mods, operation, selection } = finder;
  const { searched } = operation;
  return (
    <div className="timeless-panes">
      <TimelessSearchLists
        shown={finder.shown}
        onShow={finder.handleShow}
        lists={selection.lists}
      />
      <TimelessResults
        result={operation.result}
        request={searched}
        mods={mods}
        socket={selection.catalog?.sockets.find(
          (entry) => entry.node_id === searched?.socket_node_id,
        )}
        socketJewel={selection.saved.socket_allocate}
        jewelName={selection.jewel?.name ?? ""}
        added={operation.added}
        onApply={(seed) => {
          if (searched !== undefined) {
            operation.apply(seedApplication(searched, selection.saved, seed));
          }
        }}
      />
    </div>
  );
}

export { FinderPanes };
