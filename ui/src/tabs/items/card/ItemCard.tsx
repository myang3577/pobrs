// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemDisplay, ResolvedBase } from "./computed/use-item-display";
import {
  hasAllHeaderSlices,
  resolveItemFlankingBadges,
  resolveItemHeaderArt,
} from "../../../assets/ui-art/resolvers/item-art";
import { hasDiffs, useShownDiff } from "./slot-diff";
import { useItemDisplay, useLineToggle } from "./computed/use-item-display";
import { ItemDiffBadges } from "../pool/ItemDiffBadges";
import type { ItemSlotDiff } from "./slot-diff";
import type { JSX } from "react";
import { ModBlock } from "./ModBlock";
import { RaritySeparator } from "../../../assets/ui-art/RaritySeparator";
import { ThreeSliceHeader } from "../../../assets/ui-art/ThreeSliceHeader";
import { useAssetManifest } from "../../../assets/ui-art/resolvers/asset-context-state";
import { useMemo } from "react";
import { withKeys } from "../../../shared/with-keys";

interface ItemCardProps {
  /** Raw item text. */
  readonly raw: string;
  /** Resolved base of the item, when the backend knows the item. */
  readonly base?: ResolvedBase | undefined;
  /** ID of the item of the build that has this text. */
  readonly itemId?: number | undefined;
  /** Whether the modifiers show the ranges of their values in place of the rolled values. */
  readonly ranges?: boolean | undefined;
  /** Accessible name of the card. */
  readonly label?: string;
  /** Optional stat diff sections shown when previewing an equip or edit. */
  readonly diffs?: readonly ItemSlotDiff[] | undefined;
  /** Whether a click on a modifier line of a build item turns it off or on. */
  readonly toggleable?: boolean | undefined;
}

function cardClassName(rarity: string, isFoil: boolean, hasArt: boolean): string {
  const parts = ["item-card", `item-card-${rarity.toLowerCase()}`];
  if (isFoil) {
    parts.push("item-card-relic");
  }
  if (hasArt) {
    parts.push("item-card-art");
  }
  return parts.join(" ");
}

function propertyClassName(modified: boolean): string {
  if (modified) {
    return "item-card-value";
  }
  return "item-card-base-value";
}

function renderStatsSection(item: ItemDisplay, separatorKey: string): JSX.Element | undefined {
  const hasStats =
    item.catalyst !== undefined ||
    item.properties.length > 0 ||
    item.usage.length > 0 ||
    item.requirements.length > 0;
  if (!hasStats) {
    return undefined;
  }
  return (
    <>
      <RaritySeparator iconKey={separatorKey} />
      <ul className="item-card-block" aria-label="Item stats">
        {item.catalyst !== undefined && (
          <li className="item-card-property item-card-catalyst">
            <span className="muted">Catalyst: </span>
            <span className="item-card-value">{item.catalyst}</span>
          </li>
        )}
        {withKeys(item.properties, (property) => property.label).map(({ item: property, key }) => (
          <li key={key} className="item-card-property">
            <span className="muted">{property.label}: </span>
            <span className={propertyClassName(property.modified)}>{property.value}</span>
          </li>
        ))}
        {withKeys(item.usage, (line) => line.text).map(({ item: line, key }) => (
          <li key={key} className={`item-card-property ${propertyClassName(line.modified)}`}>
            {line.text}
          </li>
        ))}
        {item.requirements.length > 0 && (
          <li className="item-card-property">
            <span className="muted">Requires </span>
            {item.requirements.join(", ")}
          </li>
        )}
      </ul>
    </>
  );
}

function renderRunesSection(
  runes: readonly string[],
  separatorKey: string,
): JSX.Element | undefined {
  if (runes.length === 0) {
    return undefined;
  }
  return (
    <>
      <RaritySeparator iconKey={separatorKey} />
      <ul className="item-card-block" aria-label="Socketed runes">
        {withKeys(runes, (rune) => rune).map(({ item: rune, key }) => (
          <li key={key} className="item-mod item-mod-rune">
            Rune: {rune}
          </li>
        ))}
      </ul>
    </>
  );
}

function renderFlagsSection(
  flags: readonly string[],
  separatorKey: string,
): JSX.Element | undefined {
  if (flags.length === 0) {
    return undefined;
  }
  return (
    <>
      <RaritySeparator iconKey={separatorKey} />
      <ul className="item-card-block" aria-label="Item flags">
        {flags.map((flag) => (
          <li key={flag} className="item-mod item-mod-flag">
            {flag}
          </li>
        ))}
      </ul>
    </>
  );
}

/** A PoB style item card: rarity colored header, influences, catalyst, stats, runes, and mods. */
function ItemCard({
  raw,
  base,
  itemId,
  ranges = false,
  label = "Item card",
  diffs,
  toggleable = false,
}: ItemCardProps): JSX.Element {
  const assets = useAssetManifest();
  const item = useItemDisplay({ base, itemId, ranges, raw });
  const art = useMemo(
    () => resolveItemHeaderArt(assets.manifest, { isRunic: item.isRunic, rarity: item.artRarity }),
    [assets.manifest, item.artRarity, item.isRunic],
  );
  const badges = useMemo(
    () => resolveItemFlankingBadges(assets, item.badgeMarkers),
    [assets, item.badgeMarkers],
  );
  const hasHeaderArt = hasAllHeaderSlices(assets, art.headerKeys);
  const shownDiffs = useShownDiff(diffs);
  const toggle = useLineToggle(itemId, toggleable);
  return (
    <article
      className={cardClassName(item.rarity, item.artRarity === "FOIL", hasHeaderArt)}
      aria-label={label}
    >
      <ThreeSliceHeader
        className="item-card-header"
        keys={art.headerKeys}
        leftIconUrl={badges.leftUrl}
        rightIconUrl={badges.rightUrl}
      >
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
      </ThreeSliceHeader>
      {renderStatsSection(item, art.separatorKey)}
      {renderRunesSection(item.runes, art.separatorKey)}
      {item.enchants.length > 0 && <RaritySeparator iconKey={art.separatorKey} />}
      <ModBlock mods={item.enchants} label="Enchants" onToggle={toggle} />
      {item.implicits.length > 0 && <RaritySeparator iconKey={art.separatorKey} />}
      <ModBlock mods={item.implicits} label="Implicits" onToggle={toggle} />
      {item.explicits.length > 0 && <RaritySeparator iconKey={art.separatorKey} />}
      <ModBlock mods={item.explicits} label="Modifiers" onToggle={toggle} />
      {renderFlagsSection(item.flags, art.separatorKey)}
      {hasDiffs(shownDiffs) && (
        <>
          <RaritySeparator iconKey={art.separatorKey} />
          <div className="item-card-block">
            <ItemDiffBadges diffs={shownDiffs} />
          </div>
        </>
      )}
    </article>
  );
}

export { ItemCard };
