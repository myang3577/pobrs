// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { FALLBACK_STATS, hasFallbackWeights, useTimelessFallback } from "./use-timeless-fallback";
import type { IpcClient, TimelessModOption } from "../../../../backend/types";
import type { FallbackFilter } from "./FallbackRow";
import { FallbackRow } from "./FallbackRow";
import type { JSX } from "react";

/** An empty list shows no rows. */
const NO_ROWS = 0;

interface TimelessFallbackProps {
  readonly jewelType: number;
  readonly mods: readonly TimelessModOption[];
  readonly fallback: readonly FallbackFilter[];
  readonly load: IpcClient["timelessFallbackWeights"];
  readonly onChange: (jewelType: number, fallback: readonly FallbackFilter[]) => void;
}

/**
 * `Fallback Weight Mode`, `Generate`, and the `Fallback Nodes` list: weights of the Legion
 * passives that the desired list leaves out, from the gain of a stat of the build. Only jewel
 * types with fixed values have them.
 */
function TimelessFallback({
  fallback,
  jewelType,
  load,
  mods,
  onChange,
}: TimelessFallbackProps): JSX.Element | undefined {
  const generator = useTimelessFallback(load, jewelType, onChange);
  if (!hasFallbackWeights(jewelType)) {
    return undefined;
  }
  function nameOf(id: string): string {
    return mods.find((mod) => mod.id === id)?.name ?? id;
  }
  return (
    <div className="timeless-fallback">
      <div className="timeless-fallback-mode">
        <label>
          Fallback Weight Mode
          <select
            value={generator.stat}
            onChange={(event) => {
              generator.setStat(event.currentTarget.value);
            }}
          >
            {FALLBACK_STATS.map(({ label, stat }) => (
              <option key={stat} value={stat}>
                Sort by {label}
              </option>
            ))}
          </select>
        </label>
        <button type="button" disabled={generator.pending} onClick={generator.handleGenerate}>
          Generate
        </button>
      </div>
      {generator.error !== undefined && (
        <p role="alert" className="banner error">
          {generator.error}
        </p>
      )}
      {fallback.length > NO_ROWS && (
        <ul aria-label="Fallback Nodes">
          {fallback.map((filter) => (
            <FallbackRow
              key={filter.mod_id}
              name={nameOf(filter.mod_id)}
              filter={filter}
              onWeight={(weight) => {
                onChange(
                  jewelType,
                  fallback.map((entry) => {
                    if (entry.mod_id === filter.mod_id) {
                      return { ...entry, weight };
                    }
                    return entry;
                  }),
                );
              }}
              onRemove={() => {
                onChange(
                  jewelType,
                  fallback.filter((entry) => entry.mod_id !== filter.mod_id),
                );
              }}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

export { TimelessFallback };
