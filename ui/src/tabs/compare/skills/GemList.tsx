// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemEntry } from "./group-matching";
import type { JSX } from "react";
import { withKeys } from "../../../shared/with-keys";

interface GemListProps {
  readonly gems: readonly GemEntry[];
  /** Accessible name of the list. */
  readonly label: string;
}

/** ` 20/20`: the level and the quality after the gem name, for the ones that the gem has. */
function levelText(entry: GemEntry): string {
  const level = entry.gem?.level;
  const quality = entry.gem?.quality;
  const parts: string[] = [];
  if (level !== null && level !== undefined) {
    parts.push(` ${level}`);
  }
  if (quality !== null && quality !== undefined) {
    parts.push(`/${quality}`);
  }
  return parts.join("");
}

/** The aligned gems of a group: `+ ` before a gem of this side only, `- ` before a missing gem. */
function GemList({ gems, label }: GemListProps): JSX.Element {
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
        return (
          <li key={key} data-status={entry.status} data-disabled={disabled}>
            {entry.status === "additional" && <span className="compare-added">+ </span>}
            <span className={`gem-color-${entry.gem?.color ?? "none"}`}>{entry.name}</span>
            {levelText(entry)}
          </li>
        );
      })}
    </ul>
  );
}

export { GemList };
