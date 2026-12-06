// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { resolveOilArt, shortIngredientName } from "./resolvers/oil-art";
import type { AssetManifestContextValue } from "./resolvers/asset-context-state";
import { Fragment } from "react";
import type { JSX } from "react";
import { SpriteIcon } from "./SpriteIcon";
import { useAssetManifest } from "./resolvers/asset-context-state";
import { withKeys } from "../../tabs/with-keys";

const DEFAULT_OIL_ICON_SIZE = 16;
const FIRST_INDEX = 0;

interface OilRecipeChipsProps {
  readonly recipe: readonly string[];
  readonly iconSize?: number | undefined;
}

function renderOilIcon(
  assets: AssetManifestContextValue,
  options: { readonly raw: string; readonly size: number },
): JSX.Element | undefined {
  const art = resolveOilArt(assets, options.raw);
  if (art === undefined) {
    return undefined;
  }
  if (art.kind === "image") {
    return (
      <img
        className="oil-recipe-icon"
        src={art.url}
        width={options.size}
        height={options.size}
        alt=""
        aria-hidden="true"
      />
    );
  }
  return (
    <SpriteIcon
      game={assets.game}
      rect={art.rect}
      width={options.size}
      className="oil-recipe-icon"
    />
  );
}

/**
 * Renders an anoint/instill recipe with crisp inline oil/emotion icons while preserving the exact
 * `"Name • Name • Name"` text content for accessibility and tests.
 */
function OilRecipeChips({
  recipe,
  iconSize = DEFAULT_OIL_ICON_SIZE,
}: OilRecipeChipsProps): JSX.Element {
  const assets = useAssetManifest();
  return (
    <>
      {withKeys(recipe, (raw) => raw).map((entry, index) => (
        <Fragment key={entry.key}>
          {index > FIRST_INDEX && " • "}
          {renderOilIcon(assets, { raw: entry.item, size: iconSize })}
          {shortIngredientName(entry.item)}
        </Fragment>
      ))}
    </>
  );
}

export { OilRecipeChips };
