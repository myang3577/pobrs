// Indexes and zero read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { MasteryEffectView, TreeNodeView } from "../../../backend/types";
import type { JSX } from "react";

function lineClass(unsupported: readonly number[], index: number): string | undefined {
  if (unsupported.includes(index)) {
    return "tree-tooltip-unsupported";
  }
  return undefined;
}

interface LineOptions {
  readonly key: string;
  /** The `<-` or `->` of the effect of a compared mastery. */
  readonly prefix: string;
  /** Indexes of the lines that the engine does not support. */
  readonly unsupported: readonly number[];
}

/** Stat lines. Like upstream, the lines that the engine does not support show in red. */
function renderLines(lines: readonly string[], options: LineOptions): readonly JSX.Element[] {
  const { key, prefix, unsupported } = options;
  return lines.map((line, index) => (
    // Stat lines have no ID and can repeat; their order is static per node.
    // oxlint-disable-next-line react/no-array-index-key
    <div key={`${key}:${index}:${line}`} className={lineClass(unsupported, index)}>
      {prefix}
      {line}
    </div>
  ));
}

function effectLines(effect: MasteryEffectView, key: string, prefix = ""): readonly JSX.Element[] {
  return renderLines(effect.stats, { key, prefix, unsupported: effect.unsupported_lines });
}

function renderMasteryOptions(
  effects: readonly MasteryEffectView[],
  takenEffectIds: readonly number[] | undefined,
): JSX.Element | undefined {
  const available = effects.filter((effect) => takenEffectIds?.includes(effect.id) !== true);
  if (available.length === 0) {
    return undefined;
  }
  return (
    <div className="tree-diff">
      <div className="muted">Available Mastery node options are:</div>
      {available.map((effect) => (
        <div key={effect.id} className="tree-mastery-option">
          {effectLines(effect, String(effect.id))}
        </div>
      ))}
    </div>
  );
}

interface NodeStatsProps {
  /** The node as the build shows it: a timeless jewel in range changes its stats in place. */
  readonly node: TreeNodeView;
  /** The effect that the active spec allocates on a mastery. */
  readonly masteryEffect: MasteryEffectView | undefined;
  /** The effect that the compared spec allocates on a mastery, when it differs. */
  readonly comparedEffect: MasteryEffectView | undefined;
  readonly takenMasteryEffectIds: readonly number[] | undefined;
}

/**
 * The mastery lines of upstream `PassiveTreeView:AddNodeTooltip`: the effect of each spec with
 * `<-` and `->` when both allocate another effect, the effect of the compared spec when only it
 * allocates one, or the options that no other mastery takes.
 */
function renderMastery(props: NodeStatsProps): JSX.Element | readonly JSX.Element[] | undefined {
  const { node, masteryEffect, comparedEffect } = props;
  if (masteryEffect !== undefined && comparedEffect !== undefined) {
    return [
      ...effectLines(masteryEffect, "own", "<- "),
      ...effectLines(comparedEffect, "compared", "-> "),
    ];
  }
  const effect = comparedEffect ?? masteryEffect;
  if (effect !== undefined) {
    return effectLines(effect, "effect");
  }
  return renderMasteryOptions(node.mastery_effects, props.takenMasteryEffectIds);
}

/** The stat lines of the node, or its mastery lines. */
function NodeStats(props: NodeStatsProps): JSX.Element {
  const { node } = props;
  if (node.kind === "mastery" && node.replaced !== true) {
    return <>{renderMastery(props)}</>;
  }
  return (
    <>{renderLines(node.stats, { key: "stat", prefix: "", unsupported: node.unsupported_lines })}</>
  );
}

export { NodeStats };
