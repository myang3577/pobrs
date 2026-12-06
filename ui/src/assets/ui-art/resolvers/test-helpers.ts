// DOM nodes and React elements are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest } from "../../../backend/types";
import { AssetManifestProvider } from "../AssetManifestProvider";
import type { ReactNode } from "react";
import { createElement } from "react";
import { render } from "@testing-library/react";

/** Renders `ui` wrapped in `AssetManifestProvider` with the given game and manifest. */
function withManifest(
  game: Game,
  manifest: GameAssetManifest | undefined,
  ui: ReactNode,
): ReturnType<typeof render> {
  return render(createElement(AssetManifestProvider, { game, manifest }, ui));
}

/** Collects `src` URLs of every `<img>` matching `selector` inside `root`. */
function imageSrcs(root: ParentNode, selector: string): readonly string[] {
  return [...root.querySelectorAll<HTMLImageElement>(selector)].map((element) => element.src);
}

export { imageSrcs, withManifest };
