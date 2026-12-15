import type { JewelRadiusView } from "../../../backend/types";

/** A ring of the radius preview of a hovered socket: `ring.png` at `radius`, in `color`. */
interface PreviewRing {
  readonly radius: number;
  readonly color: `#${string}`;
}

/** The jewel in the hovered socket, as the radius preview reads it. */
interface PreviewJewel {
  /** A jewel with the `Variable` radius, such as Thread of Hope. */
  readonly variable: boolean;
  /** The radius of the jewel is increased (`PoE` 2 upgraded Time-Lost jewel). */
  readonly increased: boolean;
}

const VARIABLE_RADIUS = /^Radius:\s*Variable\s*$/mu;
/** The inner radius of a full disc. */
const NO_HOLE = 0;

/** Whether the jewel text has the `Variable` radius label of upstream `jewelRadiusLabel`. */
function isVariableJewel(text: string | undefined): boolean {
  return text !== undefined && VARIABLE_RADIUS.test(text);
}

/**
 * The radius preview of a hovered socket, in upstream `data.jewelRadii` order, as upstream
 * `PassiveTreeView.lua` draws it. A `Variable` jewel shows the outer and the inner edge of each
 * ring. Another jewel, or an empty socket, shows each full disc, the increased discs only for an
 * increased radius.
 */
function previewRings(radii: readonly JewelRadiusView[], jewel: PreviewJewel): PreviewRing[] {
  const rings: PreviewRing[] = [];
  for (const { color, increased, inner, outer } of radii) {
    if (jewel.variable) {
      if (inner > NO_HOLE) {
        rings.push({ color, radius: outer }, { color, radius: inner });
      }
    } else if (inner === NO_HOLE && increased === jewel.increased) {
      rings.push({ color, radius: outer });
    }
  }
  return rings;
}

export { isVariableJewel, previewRings };
