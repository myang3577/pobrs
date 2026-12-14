// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  FALLBACK_STATS,
  fallbackMode,
  savedFallbackStat,
  useTimelessFallback,
} from "./use-timeless-fallback";
import { FinderRow } from "../options/FinderRow";
import type { IpcClient } from "../../../../backend/types";
import type { JSX } from "react";
import type { SavedLists } from "../saved/use-saved-finder";

interface FallbackWeightRowProps {
  readonly jewelType: number;
  readonly load: IpcClient["timelessFallbackWeights"];
  readonly onGenerated: SavedLists["handleGenerated"];
  /** The saved `Fallback Weight Mode`: the position of its stat in the list, from 1. */
  readonly mode: number | undefined;
  readonly onMode: (mode: number) => void;
}

/**
 * `Fallback Weight Mode:` and `Generate` of upstream's finder: the weights of the Legion passives
 * from the gain of a stat of the build replace the `Fallback Nodes` list.
 */
function FallbackWeightRow(props: FallbackWeightRowProps): JSX.Element {
  const { jewelType, load, mode, onGenerated, onMode } = props;
  const selected = savedFallbackStat(mode);
  const generator = useTimelessFallback(load, { jewelType, stat: selected }, onGenerated);
  return (
    <FinderRow label="Fallback Weight Mode:">
      {(id) => (
        <>
          <select
            id={id}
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
          <button
            type="button"
            title="Click this button to generate new fallback node weights, replacing your old ones."
            disabled={generator.pending}
            onClick={generator.handleGenerate}
          >
            Generate
          </button>
          {generator.error !== undefined && (
            <span role="alert" className="banner error">
              {generator.error}
            </span>
          )}
        </>
      )}
    </FinderRow>
  );
}

export { FallbackWeightRow };
