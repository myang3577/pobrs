// Results use a local details component and inline input handlers.
/* oxlint-disable react/no-multi-comp, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable eslint/no-ternary, eslint/no-magic-numbers */

// The toggle receives a mutable DOM event.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TimelessSeedMatch, TimelessSeedSearchResult } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

function MatchedPassives({ result }: { readonly result: TimelessSeedMatch }): JSX.Element {
  return (
    <details>
      <summary>
        {result.matched_count} {result.matched_count === 1 ? "match" : "matches"}
      </summary>
      <ul className="timeless-passives">
        {result.matches.map((match) => (
          <li key={`${match.node_id}:${match.mod_id}`}>
            <div>
              {match.original_name} → {match.mod_name}
            </div>
            <div className="muted">{match.allocated ? "Allocated" : "Unallocated"}</div>
            {match.stat_lines.map((line, index) => (
              // Identical stat lines on one passive need positional disambiguation.
              // oxlint-disable-next-line react/no-array-index-key
              <div key={`${index}:${line}`}>{line}</div>
            ))}
          </li>
        ))}
      </ul>
    </details>
  );
}

function SeedTable({
  result,
  onApply,
}: {
  readonly result: TimelessSeedSearchResult;
  readonly onApply: (seed: number) => void;
}): JSX.Element {
  return (
    <table className="timeless-results" aria-label="Ranked seeds">
      <thead>
        <tr>
          <th scope="col">Seed</th>
          <th scope="col">Score</th>
          <th scope="col">Matches</th>
          <th scope="col">Action</th>
        </tr>
      </thead>
      <tbody>
        {result.results.map((row) => (
          <tr key={row.seed}>
            <th scope="row">{row.seed}</th>
            <td>{row.total_score.toLocaleString(undefined, { maximumSignificantDigits: 12 })}</td>
            <td>
              <MatchedPassives result={row} />
            </td>
            <td>
              <button
                type="button"
                onClick={() => {
                  onApply(row.seed);
                }}
              >
                Apply Seed
              </button>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function TimelessResults({
  result,
  socketAllocated,
  onApply,
}: {
  readonly result: TimelessSeedSearchResult;
  readonly socketAllocated: boolean;
  readonly onApply: (seed: number, replace: boolean) => void;
}): JSX.Element {
  const [replace, setReplace] = useState(true);
  return (
    <>
      <p role="status">
        Scanned {result.seeds_scanned} seeds · {result.total_matches} matches (showing top{" "}
        {result.results.length})
      </p>
      {result.results.length > 0 && (
        <>
          <label>
            <input
              type="checkbox"
              checked={replace}
              onChange={(event) => {
                setReplace(event.currentTarget.checked);
              }}
            />
            Replace existing jewel in socket
          </label>
          {!socketAllocated && (
            <p className="muted">
              Apply adds the jewel to the item pool. Allocate this socket to use it.
            </p>
          )}
          <SeedTable
            result={result}
            onApply={(seed) => {
              onApply(seed, replace);
            }}
          />
        </>
      )}
    </>
  );
}

export { TimelessResults };
