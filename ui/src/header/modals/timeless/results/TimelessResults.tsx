// Short ternaries pick the text of a row.
/* oxlint-disable eslint/no-ternary */

// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  TimelessModOption,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
  TimelessSocketOption,
} from "../../../../backend/types";
import { resultLabel, resultTooltip, searchOrder } from "./result-rows";
import type { JSX } from "react";

const LIST_TAB_INDEX = -1;

interface TimelessResultsProps {
  readonly result: TimelessSeedSearchResult | undefined;
  readonly request: TimelessSeedSearchRequest | undefined;
  readonly mods: readonly TimelessModOption[];
  readonly socket: TimelessSocketOption | undefined;
  /** `Socket Jewel`: the added jewel goes into its socket. */
  readonly socketJewel: boolean;
  readonly jewelName: string;
  /** The seeds that the user added to the build. Upstream greys their rows. */
  readonly added: ReadonlySet<number>;
  readonly onApply: (seed: number) => void;
}

function socketLine(
  socket: TimelessSocketOption | undefined,
  socketJewel: boolean,
): readonly string[] {
  if (!socketJewel || socket === undefined) {
    return [];
  }
  if (socket.allocated) {
    return [`It will be socketed into ${socket.label}.`];
  }
  return ["That jewel socket is not allocated, so the jewel will only be added to your items."];
}

/**
 * The results of upstream's finder (`TimelessJewelListControl`): one row for each seed with the
 * weight of each passive. A double click adds the jewel to the build; its row then greys out.
 */
function TimelessResults(props: TimelessResultsProps): JSX.Element {
  const { added, jewelName, mods, request, result } = props;
  const order = request === undefined ? [] : searchOrder(request);
  return (
    <div className="timeless-results">
      {result !== undefined && (
        <p role="status">
          Scanned {result.seeds_scanned} seeds · {result.total_matches} matches (showing top{" "}
          {result.results.length})
        </p>
      )}
      <div role="listbox" aria-label="Search results" tabIndex={LIST_TAB_INDEX}>
        {result?.results.map((match) => {
          const isAdded = added.has(match.seed);
          const heading = isAdded
            ? [`${jewelName} ${match.seed} was successfully added to your build.`]
            : [
                "Double click to add this jewel to your build.",
                ...socketLine(props.socket, props.socketJewel),
              ];
          return (
            <button
              key={match.seed}
              type="button"
              role="option"
              aria-selected={false}
              className={isAdded ? "muted" : undefined}
              title={resultTooltip(match, { heading, mods, order })}
              onDoubleClick={() => {
                if (!isAdded) {
                  props.onApply(match.seed);
                }
              }}
            >
              {resultLabel(match, order)}
            </button>
          );
        })}
      </div>
    </div>
  );
}

export { TimelessResults };
