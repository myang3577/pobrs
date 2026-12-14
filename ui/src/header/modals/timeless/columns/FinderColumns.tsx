// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import {
  MILITANT_FAITH,
  PROTECTING_TYPES,
  RECLAIMED_MALEVOLENCE,
  protectable,
} from "../options/finder-options";
import { AscendancyOutcome } from "./AscendancyOutcome";
import { DevotionModifiers } from "./DevotionModifiers";
import { FallbackWeightRow } from "../fallback/FallbackWeightRow";
import type { Finder } from "../use-finder";
import type { JSX } from "react";
import { NodeWeightSliders } from "../weights/NodeWeightSliders";
import { ProtectedNodes } from "./ProtectedNodes";
import { TimelessJewelRows } from "../options/TimelessJewelRows";
import { TotalMinimumWeightRow } from "../weights/TotalMinimumWeightRow";

/** The left column: `Required ascendancy outcome:` and the protected passives. */
function leftColumn({ mods, selection }: Finder): JSX.Element {
  const { catalog, lists, options } = selection;
  const showProtected =
    PROTECTING_TYPES.has(options.jewelType) &&
    options.allocatedOnly &&
    options.socketId !== undefined;
  return (
    <div className="timeless-column">
      {options.jewelType === RECLAIMED_MALEVOLENCE && (
        <AscendancyOutcome
          mods={mods}
          desired={lists.lists.desired}
          onDesired={(text) => {
            lists.setList("desired", text);
          }}
        />
      )}
      {showProtected && (
        <ProtectedNodes
          nodes={protectable(catalog, options)}
          protectedNodes={options.protectedNodes}
          onChange={(protectedNodes) => {
            selection.setOptions({ protectedNodes });
          }}
        />
      )}
    </div>
  );
}

/**
 * The three columns of upstream's finder: the ascendancy outcome and the protected passives, the
 * search options with right-aligned labels, and the Devotion modifiers.
 */
function FinderColumns({ finder }: { readonly finder: Finder }): JSX.Element {
  const { mods, operation, selection, weights } = finder;
  const { options } = selection;
  return (
    <div className="timeless-columns">
      {leftColumn(finder)}
      <div className="timeless-settings">
        <TimelessJewelRows
          catalog={selection.catalog}
          options={options}
          saved={selection.saved}
          onChange={(patch) => {
            selection.setOptions(patch);
            operation.clear();
          }}
          onSave={selection.handleSave}
        />
        <NodeWeightSliders controls={weights} mods={mods} />
        <FallbackWeightRow
          jewelType={options.jewelType}
          load={finder.loadWeights}
          mode={selection.saved.fallback_weight_mode}
          onGenerated={selection.lists.handleGenerated}
          onMode={(mode) => {
            selection.handleSave({ fallback_weight_mode: mode });
          }}
        />
        <TotalMinimumWeightRow
          value={selection.totalMinimumWeight}
          onChange={selection.handleTotalMinimumWeight}
        />
      </div>
      <div className="timeless-column">
        {options.jewelType === MILITANT_FAITH && (
          <DevotionModifiers saved={selection.saved} onSave={selection.handleSave} />
        )}
      </div>
    </div>
  );
}

export { FinderColumns };
