// Hover tooltip of a gem: the lines of upstream `GemTooltip.lua`, which the backend builds.

import type { Game } from "../index";
import type { GemColor } from "../gems";

/** The color of tooltip text: an upstream color code. */
type GemTextColor =
  | "description"
  | "gem"
  | "label"
  | "magic"
  | "negative"
  | "normal"
  | "tip"
  | "unique"
  | "unsupported"
  | "warning";

/** Text in one color. */
interface GemTextSpan {
  readonly color: GemTextColor;
  readonly text: string;
}

/** How a tooltip line shows. A separator has no text. */
type GemLineStyle = "body" | "italic" | "separator" | "title";

/** A line of a gem tooltip. */
interface GemTooltipLine {
  readonly style: GemLineStyle;
  readonly spans: readonly GemTextSpan[];
}

/** Position of a gem in the active skill set. */
interface GemSocket {
  readonly group_index: number;
  readonly gem_index: number;
}

/** Hover tooltip of a gem. The gem resolves by gem ID, then skill ID, then name. */
interface GemTooltip {
  readonly name: string;
  /** `null` when only a skill matches, for example an item-granted skill. */
  readonly gem_id: string | null;
  readonly skill_id: string;
  readonly color: GemColor;
  /** The lines of the gem tooltip, in upstream order. */
  readonly lines: readonly GemTooltipLine[];
  /** The lines of the tooltip of the gem quality: the quality stats at +20% quality. */
  readonly quality_lines: readonly GemTooltipLine[];
}

/** Parameters for `getGemTooltip`. `null` IDs resolve the gem by its name. */
interface GemTooltipRequest {
  readonly game: Game;
  readonly nameSpec: string;
  readonly gemId: string | null;
  readonly skillId: string | null;
  readonly level: number;
  readonly quality: number;
  /** The gem in the active build, for its bonuses. `null` for a gem that is in no group. */
  readonly socket: GemSocket | null;
}

export type {
  GemLineStyle,
  GemSocket,
  GemTextColor,
  GemTextSpan,
  GemTooltip,
  GemTooltipLine,
  GemTooltipRequest,
};
