// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode } from "react";
import type { ItemDetails } from "./item-details";
import type { ItemSide } from "../item-rows";
import { modMark } from "./mod-diff";
import { withKeys } from "../../../../shared/with-keys";

interface ExpandedItemProps {
  readonly side: ItemSide | undefined;
  readonly details: ItemDetails | undefined;
  /** The modifier lines of the item on the other side, by template. */
  readonly other: ReadonlyMap<string, string>;
  /** Controls over the top right of the item, as upstream draws "Copy" and "Equip". */
  readonly children?: ReactNode;
}

/**
 * The name, values, and marked modifier lines of one item of the expanded mode. Each modifier
 * section is a list of its own, as upstream leaves a gap between the sections.
 */
function ExpandedItem({ side, details, other, children }: ExpandedItemProps): JSX.Element {
  if (side === undefined || details === undefined) {
    return <p className="muted">(empty)</p>;
  }
  return (
    <div className="compare-item-expanded">
      {children}
      <div className={`item-card-${side.rarity} compare-item-name`}>{side.title}</div>
      {withKeys(details.properties, (line) => line).map(({ item: line, key }) => (
        <div key={key} className="muted">
          {line}
        </div>
      ))}
      <div role="group" aria-label={`Modifiers of ${side.title}`}>
        {withKeys(details.modSections, (lines) => lines.join("\n")).map(
          ({ item: lines, key: sectionKey }) => (
            <ul key={sectionKey} className="compare-item-mods">
              {withKeys(lines, (line) => line).map(({ item: line, key }) => {
                const mark = modMark(line, other);
                return (
                  <li key={key} data-mark={mark.trim()}>
                    {mark}
                    {line}
                  </li>
                );
              })}
            </ul>
          ),
        )}
      </div>
      {details.flags.map((flag) => (
        <div key={flag} className="compare-removed">
          {flag}
        </div>
      ))}
    </div>
  );
}

export { ExpandedItem };
