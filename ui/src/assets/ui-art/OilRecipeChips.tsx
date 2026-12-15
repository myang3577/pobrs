// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { resolveOilIconUrl, shortIngredientName } from "./resolvers/oil-art";
import type { AssetManifestContextValue } from "./resolvers/asset-context-state";
import { Fragment } from "react";
import type { JSX } from "react";
import { useAssetManifest } from "./resolvers/asset-context-state";
import { withKeys } from "../../shared/with-keys";

const DEFAULT_OIL_ICON_SIZE = 16;
const FIRST_INDEX = 0;

interface OilRecipeChipsProps {
  readonly recipe: readonly string[];
}

function renderOilIcon(
  assets: AssetManifestContextValue,
  options: { readonly raw: string; readonly size: number },
): JSX.Element | undefined {
  const url = resolveOilIconUrl(assets, options.raw);
  if (url === undefined) {
    return undefined;
  }
  return (
    <img
      className="oil-recipe-icon"
      src={url}
      width={options.size}
      height={options.size}
      alt=""
      aria-hidden="true"
    />
  );
}

/**
 * Renders an anoint/instill recipe with crisp inline oil/emotion icons while preserving the exact
 * `"Name • Name • Name"` text content for accessibility and tests.
 */
function OilRecipeChips({ recipe }: OilRecipeChipsProps): JSX.Element {
  const assets = useAssetManifest();
  return (
    <>
      {withKeys(recipe, (raw) => raw).map((entry, index) => (
        <Fragment key={entry.key}>
          {index > FIRST_INDEX && " • "}
          {renderOilIcon(assets, { raw: entry.item, size: DEFAULT_OIL_ICON_SIZE })}
          {shortIngredientName(entry.item)}
        </Fragment>
      ))}
    </>
  );
}

export { OilRecipeChips };
