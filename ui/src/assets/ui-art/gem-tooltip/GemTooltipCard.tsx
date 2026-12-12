// The card uses small local section components. Zero and one are counts, not magic numbers.
/* oxlint-disable react/no-multi-comp, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemEffectTooltip, GemTooltip } from "../../../backend/types/gems";
import {
  effectLines,
  gemColorClass,
  requirementsLine,
  statLines,
  tagsLine,
} from "./gem-tooltip-format";
import { inactiveReason, levelLines, qualityLines } from "./gem-state-format";
import type { GemTooltipState } from "./gem-tooltip-loader";
import type { JSX } from "react";
import { withKeys } from "../../../shared/with-keys";

function TooltipLines({ lines }: { readonly lines: readonly string[] }): JSX.Element | undefined {
  if (lines.length === 0) {
    return undefined;
  }
  return (
    <ul className="gem-tooltip-lines">
      {withKeys(lines, (line) => line).map(({ key, item }) => (
        <li key={key}>{item}</li>
      ))}
    </ul>
  );
}

interface EffectSectionProps {
  readonly effect: GemEffectTooltip;
  /** Whether the section shows the effect name. A gem with one effect shows only the gem name. */
  readonly titled: boolean;
}

function EffectSection({ effect, titled }: EffectSectionProps): JSX.Element {
  return (
    <section className="gem-tooltip-effect">
      {titled && <h4 className="gem-tooltip-effect-name">{effect.name}</h4>}
      <TooltipLines lines={effectLines(effect)} />
      {effect.quality_stats.length > 0 && <h5 className="gem-tooltip-subhead">Quality bonus</h5>}
      <TooltipLines lines={statLines(effect.quality_stats)} />
      {withKeys(effect.stat_sets, (set) => set.label ?? "stats").map(({ key, item: set }) => (
        <div key={key} className="gem-tooltip-stat-set">
          {set.label !== null && <h5 className="gem-tooltip-subhead">{set.label}</h5>}
          <TooltipLines lines={statLines(set.stats)} />
        </div>
      ))}
    </section>
  );
}

function GemTooltipDetails({ tooltip }: { readonly tooltip: GemTooltip }): JSX.Element {
  const requirements = requirementsLine(tooltip.requirements);
  const reason = inactiveReason(tooltip);
  const titled = tooltip.effects.length > 1;
  return (
    <>
      {tooltip.tags.length > 0 && <p className="gem-tooltip-tags">{tagsLine(tooltip.tags)}</p>}
      {reason !== undefined && <p className="badge warn">{reason}</p>}
      {[...levelLines(tooltip), ...qualityLines(tooltip)].map((line) => (
        <p key={line} className="gem-tooltip-level">
          {line}
        </p>
      ))}
      {requirements !== undefined && <p className="gem-tooltip-req">{requirements}</p>}
      {withKeys(tooltip.effects, (effect) => effect.skill_id).map(({ key, item }) => (
        <EffectSection key={key} effect={item} titled={titled} />
      ))}
    </>
  );
}

interface GemTooltipCardProps {
  /** The gem name to show while the tooltip loads or when it failed. */
  readonly nameSpec: string;
  readonly state: GemTooltipState;
}

function readyTooltip(state: GemTooltipState): GemTooltip | undefined {
  if (state.status === "ready") {
    return state.tooltip;
  }
  return undefined;
}

/** The gem name in its attribute color, and the details when the tooltip loaded. */
function GemTooltipCard({ nameSpec, state }: GemTooltipCardProps): JSX.Element {
  const tooltip = readyTooltip(state);
  return (
    <div className="gem-tooltip-body">
      <p className={`gem-tooltip-name ${gemColorClass(tooltip?.color)}`}>
        {tooltip?.name ?? nameSpec}
      </p>
      {tooltip !== undefined && <GemTooltipDetails tooltip={tooltip} />}
      {state.status === "loading" && <p className="muted">Loading gem details…</p>}
      {state.status === "error" && <p className="muted">{state.message}</p>}
    </div>
  );
}

export { GemTooltipCard };
