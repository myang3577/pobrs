// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ItemDiffBadges } from "../pool/ItemDiffBadges";
import type { JSX } from "react";
import { ModBlock } from "./ModBlock";
import type { StatDelta } from "../../../backend/types";
import { parseItemDisplay } from "./item-display";
import { useMemo } from "react";
import { withKeys } from "../../with-keys";

interface ItemCardProps {
  /** Raw item text. */
  readonly raw: string;
  /** Accessible name of the card. */
  readonly label?: string;
  /** Optional headline stat deltas shown when previewing an equip or edit. */
  readonly deltas?: readonly StatDelta[] | undefined;
  /** Optional target slot label for the stat diff block. */
  readonly diffSlot?: string | undefined;
}

/** A PoB style item card: rarity colored header, influences, catalyst, stats, runes, and mods. */
function ItemCard({ raw, label = "Item card", deltas, diffSlot }: ItemCardProps): JSX.Element {
  const item = useMemo(() => parseItemDisplay(raw), [raw]);
  const hasStats =
    item.catalyst !== undefined || item.properties.length > 0 || item.requirements.length > 0;
  return (
    <article className={`item-card item-card-${item.rarity.toLowerCase()}`} aria-label={label}>
      <header className="item-card-header">
        <div className="item-card-name">{item.name}</div>
        {item.baseType !== undefined && <div className="item-card-base">{item.baseType}</div>}
        {item.influences.length > 0 && (
          <div className="item-card-influences" aria-label="Item influences">
            {item.influences.map((influence) => (
              <span key={influence} className="item-card-influence">
                {influence}
              </span>
            ))}
          </div>
        )}
      </header>
      {hasStats && (
        <ul className="item-card-block" aria-label="Item stats">
          {item.catalyst !== undefined && (
            <li className="item-card-property item-card-catalyst">
              <span className="muted">Catalyst: </span>
              <span className="item-card-value">{item.catalyst}</span>
            </li>
          )}
          {withKeys(item.properties, (property) => property.label).map(
            ({ item: property, key }) => (
              <li key={key} className="item-card-property">
                <span className="muted">{property.label}: </span>
                <span className="item-card-value">{property.value}</span>
              </li>
            ),
          )}
          {item.requirements.length > 0 && (
            <li className="item-card-property">
              <span className="muted">Requires </span>
              {item.requirements.join(", ")}
            </li>
          )}
        </ul>
      )}
      {item.runes.length > 0 && (
        <ul className="item-card-block" aria-label="Socketed runes">
          {withKeys(item.runes, (rune) => rune).map(({ item: rune, key }) => (
            <li key={key} className="item-mod item-mod-rune">
              Rune: {rune}
            </li>
          ))}
        </ul>
      )}
      <ModBlock mods={item.enchants} label="Enchants" />
      <ModBlock mods={item.implicits} label="Implicits" />
      <ModBlock mods={item.explicits} label="Modifiers" />
      {item.flags.length > 0 && (
        <ul className="item-card-block" aria-label="Item flags">
          {item.flags.map((flag) => (
            <li key={flag} className="item-mod item-mod-flag">
              {flag}
            </li>
          ))}
        </ul>
      )}
      {deltas !== undefined && deltas.length > 0 && (
        <div className="item-card-block">
          <ItemDiffBadges deltas={deltas} slot={diffSlot} />
        </div>
      )}
    </article>
  );
}

export { ItemCard };
