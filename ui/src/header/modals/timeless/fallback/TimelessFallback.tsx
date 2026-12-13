// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  FALLBACK_STATS,
  fallbackMode,
  rollsStats,
  savedFallbackStat,
  useTimelessFallback,
} from "./use-timeless-fallback";
import type { IpcClient, TimelessModOption } from "../../../../backend/types";
import { FallbackRow } from "./FallbackRow";
import type { FinderFilter } from "../saved/search-list";
import type { JSX } from "react";

/** An empty list shows no rows. */
const NO_ROWS = 0;

interface TimelessFallbackProps {
  readonly jewelType: number;
  readonly mods: readonly TimelessModOption[];
  readonly fallback: readonly FinderFilter[];
  readonly load: IpcClient["timelessFallbackWeights"];
  readonly onChange: (jewelType: number, fallback: readonly FinderFilter[]) => void;
  /** The saved `Fallback Weight Mode`: the position of its stat in the list, from 1. */
  readonly mode: number | undefined;
  readonly onMode: (mode: number) => void;
}

/**
 * `Fallback Weight Mode`, `Generate`, and the `Fallback Nodes` list: weights of the Legion
 * passives that the desired list leaves out, from the gain of a stat of the build. A jewel that
 * rolls its stats gets a weight for each point of the first two rolls.
 */
function TimelessFallback({
  fallback,
  jewelType,
  load,
  mode,
  mods,
  onChange,
  onMode,
}: TimelessFallbackProps): JSX.Element {
  const selected = savedFallbackStat(mode);
  const generator = useTimelessFallback(load, { jewelType, stat: selected }, onChange);
  function edit(id: string, patch: Partial<FinderFilter>): void {
    onChange(
      jewelType,
      fallback.map((entry) => {
        if (entry.mod_id === id) {
          return { ...entry, ...patch };
        }
        return entry;
      }),
    );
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
            value={selected}
            onChange={(event) => {
              onMode(fallbackMode(event.currentTarget.selectedIndex));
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
              rolls={rollsStats(jewelType)}
              onEdit={(patch) => {
                edit(filter.mod_id, patch);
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
