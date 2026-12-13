// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemDetails } from "./item-details";
import type { ItemSide } from "./item-rows";
import type { JSX } from "react";
import { modMark } from "./mod-diff";
import { withKeys } from "../../../shared/with-keys";

interface ExpandedItemProps {
  readonly side: ItemSide | undefined;
  readonly details: ItemDetails | undefined;
  /** The modifier lines of the item on the other side, by template. */
  readonly other: ReadonlyMap<string, string>;
}

/** The name, values, and marked modifier lines of one item of the expanded mode. */
function ExpandedItem({ side, details, other }: ExpandedItemProps): JSX.Element {
  if (side === undefined || details === undefined) {
    return <p className="muted">(empty)</p>;
  }
  return (
    <div className="compare-item-expanded">
      <div className={`item-card-${side.rarity} compare-item-name`}>{side.title}</div>
      {withKeys(details.properties, (line) => line).map(({ item: line, key }) => (
        <div key={key} className="muted">
          {line}
        </div>
      ))}
      <ul className="compare-item-mods" aria-label={`Modifiers of ${side.title}`}>
        {withKeys(details.mods, (line) => line).map(({ item: line, key }) => {
          const mark = modMark(line, other);
          return (
            <li key={key} data-mark={mark.trim()}>
              {mark}
              {line}
            </li>
          );
        })}
      </ul>
      {details.flags.map((flag) => (
        <div key={flag} className="compare-removed">
          {flag}
        </div>
      ))}
    </div>
  );
}

export { ExpandedItem };
