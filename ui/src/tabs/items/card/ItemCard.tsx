// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  resolveItemFlankingBadges,
  resolveItemHeaderArt,
} from "../../../assets/ui-art/resolvers/item-art";
import {
  resolveUiIconUrl,
  useAssetManifest,
} from "../../../assets/ui-art/resolvers/asset-context-state";
import { ItemDiffBadges } from "../pool/ItemDiffBadges";
import type { JSX } from "react";
import { ModBlock } from "./ModBlock";
import { RaritySeparator } from "../../../assets/ui-art/RaritySeparator";
import type { StatDelta } from "../../../backend/types";
import { ThreeSliceHeader } from "../../../assets/ui-art/ThreeSliceHeader";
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

type ParsedItem = ReturnType<typeof parseItemDisplay>;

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

function renderStatsSection(item: ParsedItem, separatorKey: string): JSX.Element | undefined {
  const hasStats =
    item.catalyst !== undefined || item.properties.length > 0 || item.requirements.length > 0;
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
            <span className="item-card-value">{property.value}</span>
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
function ItemCard({ raw, label = "Item card", deltas, diffSlot }: ItemCardProps): JSX.Element {
  const { game, manifest } = useAssetManifest();
  const item = useMemo(() => parseItemDisplay(raw), [raw]);
  const art = useMemo(
    () => resolveItemHeaderArt(manifest, { isRunic: item.isRunic, rarity: item.artRarity }),
    [item.artRarity, item.isRunic, manifest],
  );
  const badges = useMemo(
    () => resolveItemFlankingBadges(game, manifest, item.badgeMarkers),
    [game, item.badgeMarkers, manifest],
  );
  const hasHeaderArt = resolveUiIconUrl(game, manifest, art.headerKeys.left) !== undefined;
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
      <ModBlock mods={item.enchants} label="Enchants" />
      {item.implicits.length > 0 && <RaritySeparator iconKey={art.separatorKey} />}
      <ModBlock mods={item.implicits} label="Implicits" />
      {item.explicits.length > 0 && <RaritySeparator iconKey={art.separatorKey} />}
      <ModBlock mods={item.explicits} label="Modifiers" />
      {renderFlagsSection(item.flags, art.separatorKey)}
      {deltas !== undefined && deltas.length > 0 && (
        <>
          <RaritySeparator iconKey={art.separatorKey} />
          <div className="item-card-block">
            <ItemDiffBadges deltas={deltas} slot={diffSlot} />
          </div>
        </>
      )}
    </article>
  );
}

export { ItemCard };
