// Zero is the point count of an absent part and the budget of a build without one.
// Weapon sets are numbered 1, 2, and 3, matching the build file.
/* oxlint-disable eslint/no-magic-numbers */

// Inline click wrapper avoids leaking the DOM event into a zero-arg callback.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { AllocMode, AllocationCounts, Game, WeaponSetCounts } from "../../../backend/types";
import type { JSX } from "react";
import { WEAPON_SET_COLORS } from "../../draw/weapon-sets";
import { progressText } from "./point-progress";

type WeaponSetNumber = 1 | 2 | 3;

interface PointSummaryProps {
  readonly game?: Game | undefined;
  readonly counts: AllocationCounts;
  /** Active passive allocation mode (`PoE` 2). */
  readonly allocMode?: AllocMode | undefined;
  /** Cycles `PoE` 2 passive allocation mode on click, matching upstream `Build.lua`. */
  readonly onCycleAllocMode?: (() => void) | undefined;
}

function budgetText(used: number, max: number): string {
  if (max > 0) {
    return `${used} / ${max}`;
  }
  return `${used}`;
}

function isOver(used: number, max: number): boolean {
  return max > 0 && used > max;
}

function partClass(over: boolean): string {
  if (over) {
    return "point-summary-part point-summary-over";
  }
  return "point-summary-part";
}

function weaponSetNumber(index: number): WeaponSetNumber {
  if (index === 0) {
    return 1;
  }
  if (index === 1) {
    return 2;
  }
  return 3;
}

function weaponSetEntries(sets: WeaponSetCounts): readonly {
  readonly set: WeaponSetNumber;
  readonly used: number;
  readonly max: number;
}[] {
  return sets.used.slice(0, sets.count).map((used, index) => ({
    max: sets.max,
    set: weaponSetNumber(index),
    used,
  }));
}

function weaponSetColor(
  set: WeaponSetNumber,
  over: boolean,
): { readonly color: string } | undefined {
  if (over) {
    return undefined;
  }
  return { color: WEAPON_SET_COLORS[set].edge };
}

function allocModeLabel(mode: AllocMode | undefined): string {
  if (mode === 1 || mode === 2 || mode === 3) {
    return `Weapon Set ${mode}`;
  }
  return "Main";
}

function resolveGame(game: Game | undefined, counts: AllocationCounts): Game {
  if (game !== undefined) {
    return game;
  }
  if (counts.weapon_sets !== undefined) {
    return "poe2";
  }
  return "poe1";
}

/**
 * Upstream top-bar `pointDisplay`: compact `X / Y  A / 8` for `PoE` 1, and
 * `X / Y  W1 / 24  W2 / 24 [ W3 / 24 ]  A / 8` for `PoE` 2. In `PoE` 2, clicking cycles the
 * passive allocation mode (`Main -> Set 1 -> Set 2 [-> Set 3] -> Main`).
 */
function PointSummary({
  game,
  counts,
  allocMode,
  onCycleAllocMode,
}: PointSummaryProps): JSX.Element {
  const resolvedGame = resolveGame(game, counts);
  const tooltip = progressText(counts.progress, resolvedGame);
  const passiveOver = isOver(counts.budget_points, counts.max_points);
  const ascendOver = isOver(counts.ascendancy, counts.max_ascendancy);
  const sets = counts.weapon_sets;
  const content = (
    <>
      <span className={partClass(passiveOver)} data-point-kind="passive">
        {budgetText(counts.budget_points, counts.max_points)}
      </span>
      {sets !== undefined &&
        weaponSetEntries(sets).map((entry) => {
          const over = isOver(entry.used, entry.max);
          return (
            <span
              key={entry.set}
              className={partClass(over)}
              data-point-kind={`weapon-set-${entry.set}`}
              style={weaponSetColor(entry.set, over)}
            >
              {budgetText(entry.used, entry.max)}
            </span>
          );
        })}
      <span
        className={`${partClass(ascendOver)} point-summary-ascendancy`}
        data-point-kind="ascendancy"
      >
        {budgetText(counts.ascendancy, counts.max_ascendancy)}
      </span>
    </>
  );

  if (resolvedGame === "poe2" && onCycleAllocMode !== undefined) {
    return (
      <button
        type="button"
        className="tree-points point-summary point-summary-button"
        title={tooltip}
        aria-label={`Passive points (allocation mode: ${allocModeLabel(allocMode)}, click to cycle)`}
        onClick={() => {
          onCycleAllocMode();
        }}
      >
        {content}
      </button>
    );
  }

  return (
    <span className="tree-points point-summary" title={tooltip}>
      {content}
    </span>
  );
}

export { PointSummary };
