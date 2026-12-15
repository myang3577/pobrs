// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game } from "../../../backend/types";
import type { GemEntry } from "./group-matching";
import type { JSX } from "react";
import { withKeys } from "../../../shared/with-keys";

interface GemListProps {
  readonly game: Game;
  readonly gems: readonly GemEntry[];
  /** Accessible name of the list. */
  readonly label: string;
  /** Gems that the hovered gem supports, or that support it, with the hovered gem. */
  readonly highlighted: ReadonlySet<GemEntry>;
  readonly onHover: (entry: GemEntry) => void;
  readonly onHoverEnd: () => void;
}

function qualityText(quality: number | null, isPoe2Support: boolean): string {
  if (quality === null) {
    return "";
  }
  if (isPoe2Support) {
    return ` ${quality}`;
  }
  return `/${quality}`;
}

function levelPart(level: number | null, isPoe2Support: boolean): string {
  if (isPoe2Support || level === null) {
    return "";
  }
  return ` ${level}`;
}

/**
 * ` 20/20` for PoE 1 gems and PoE 2 active gems; ` 20` (quality only) for PoE 2 support gems,
 * matching upstream `CompareTab.lua:4199-4200` (PoE 1) and `4141-4147` (PoE 2).
 */
function levelText(entry: GemEntry, game: Game): string {
  const { gem } = entry;
  if (gem === undefined) {
    return "";
  }
  const isPoe2Support = game === "poe2" && gem.is_support;
  return `${levelPart(gem.level, isPoe2Support)}${qualityText(gem.quality, isPoe2Support)}`;
}

/** The aligned gems of a group: `+ ` before a gem of this side only, `- ` before a missing gem. */
function GemList({
  game,
  gems,
  label,
  highlighted,
  onHover,
  onHoverEnd,
}: GemListProps): JSX.Element {
  return (
    <ul className="compare-gems" aria-label={label}>
      {withKeys(gems, (entry) => entry.name).map(({ item: entry, key }) => {
        if (entry.status === "missing") {
          return (
            <li key={key} data-status="missing" className="compare-removed">
              - {entry.name}
            </li>
          );
        }
        const disabled = entry.gem?.enabled === false;
        function show(): void {
          onHover(entry);
        }
        return (
          <li
            key={key}
            data-status={entry.status}
            data-disabled={disabled}
            data-highlighted={highlighted.has(entry)}
          >
            {entry.status === "additional" && <span className="compare-added">+ </span>}
            <button
              type="button"
              className={`hover-label gem-color-${entry.gem?.color ?? "none"}`}
              onBlur={onHoverEnd}
              onFocus={show}
              onMouseEnter={show}
              onMouseLeave={onHoverEnd}
            >
              {entry.name}
            </button>
            {levelText(entry, game)}
          </li>
        );
      })}
    </ul>
  );
}

export { GemList };
