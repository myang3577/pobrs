// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CSSProperties, JSX, ReactNode } from "react";
import { resolveUiIconUrl, useAssetManifest } from "./resolvers/asset-context-state";
import type { ThreeSliceKeys } from "./resolvers/item-art";
import { useMemo } from "react";

interface ThreeSliceHeaderProps {
  readonly keys: ThreeSliceKeys | undefined;
  readonly className?: string | undefined;
  /** Optional left-side badge icon URL (for example an item influence symbol). */
  readonly leftIconUrl?: string | undefined;
  /** Optional right-side badge icon URL. */
  readonly rightIconUrl?: string | undefined;
  readonly children: ReactNode;
}

interface SliceUrls {
  readonly left: string;
  readonly middle: string;
  readonly right: string;
}

function resolveSliceUrls(
  keys: ThreeSliceKeys | undefined,
  resolve: (key: string) => string | undefined,
): SliceUrls | undefined {
  if (keys === undefined) {
    return undefined;
  }
  const left = resolve(keys.left);
  const middle = resolve(keys.middle);
  const right = resolve(keys.right);
  if (left === undefined || middle === undefined || right === undefined) {
    return undefined;
  }
  return { left, middle, right };
}

function threeSliceClass(className: string | undefined): string {
  if (className === undefined) {
    return "poe-three-slice";
  }
  return `${className} poe-three-slice`;
}

function buildMidStyle(
  middleUrl: string | undefined,
  height: number | undefined,
): CSSProperties | undefined {
  if (middleUrl === undefined) {
    return undefined;
  }
  return { backgroundImage: `url("${middleUrl}")`, minHeight: height };
}

/**
 * Renders a PoE 3-slice header bar (`left` cap, `middle` repeat, `right` cap) with optional
 * flanking influence/special badge icons. Falls back cleanly to a plain styled header when
 * `manifest` is absent or any slice asset key is missing.
 */
function ThreeSliceHeader({
  keys,
  className,
  leftIconUrl,
  rightIconUrl,
  children,
}: ThreeSliceHeaderProps): JSX.Element {
  const assets = useAssetManifest();
  const slices = resolveSliceUrls(keys, (key) => resolveUiIconUrl(assets, key));
  const middleUrl = slices?.middle;
  const minHeight = keys?.height;
  const midStyle = useMemo(() => buildMidStyle(middleUrl, minHeight), [middleUrl, minHeight]);

  if (slices === undefined) {
    return <header className={className}>{children}</header>;
  }
  return (
    <header className={threeSliceClass(className)} style={midStyle}>
      <img
        className="poe-three-slice-cap poe-three-slice-left"
        src={slices.left}
        alt=""
        aria-hidden="true"
      />
      {leftIconUrl !== undefined && (
        <img
          className="poe-three-slice-badge poe-three-slice-badge-left"
          src={leftIconUrl}
          alt=""
          aria-hidden="true"
        />
      )}
      <div className="poe-three-slice-content">{children}</div>
      {rightIconUrl !== undefined && (
        <img
          className="poe-three-slice-badge poe-three-slice-badge-right"
          src={rightIconUrl}
          alt=""
          aria-hidden="true"
        />
      )}
      <img
        className="poe-three-slice-cap poe-three-slice-right"
        src={slices.right}
        alt=""
        aria-hidden="true"
      />
    </header>
  );
}

export { ThreeSliceHeader };
