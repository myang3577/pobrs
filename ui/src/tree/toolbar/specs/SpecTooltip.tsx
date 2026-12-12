// Zero is the count of an absent part.
/* oxlint-disable eslint/no-magic-numbers */

import type { SpecRefund, TreeSpecTooltip } from "../../../backend/types/tree/specs";
import type { JSX } from "react";
import { StatDiffSection } from "../../../shared/StatDiffSection";

function nodeWord(count: number, kind: string): string {
  if (count === 1) {
    return `${kind} node`;
  }
  return `${kind} nodes`;
}

/** The gold and the nodes that a switch to the spec refunds, like upstream. */
function renderRefund(refund: SpecRefund): JSX.Element {
  const { ascendancy_nodes: ascendancy, gold, passive_nodes: passive } = refund;
  return (
    <div className="spec-tooltip-refund">
      <div>
        <span className="gold-text">{gold.toLocaleString("en-US")} Gold</span> required to switch to
        this tree.
      </div>
      {passive > 0 && (
        <div className="spec-tooltip-indent">
          {passive} {nodeWord(passive, "Passive")} to be refunded.
        </div>
      )}
      {ascendancy > 0 && (
        <div className="spec-tooltip-indent">
          {ascendancy} {nodeWord(ascendancy, "Ascendancy")} to be refunded.
        </div>
      )}
    </div>
  );
}

/** The stat change and the respec gold of a switch to a spec that is not active. */
function renderSwitch(tooltip: TreeSpecTooltip): JSX.Element | undefined {
  const { switch: change } = tooltip;
  if (change === null) {
    return undefined;
  }
  return (
    <>
      <StatDiffSection
        heading="Switching to this tree will give you"
        deltas={change.deltas}
        className="tree-diff"
      />
      {change.refund !== null && renderRefund(change.refund)}
    </>
  );
}

/**
 * The tooltip of a tree spec, like the tooltip of upstream's tree list (`TreeTab.lua`): the class,
 * the points and sockets, the stat change of a switch to it, the gold to respec, and the version.
 */
function SpecTooltip({ tooltip }: { readonly tooltip: TreeSpecTooltip }): JSX.Element {
  const { jewel_sockets: sockets, row } = tooltip;
  return (
    <div className="spec-tooltip">
      <div>Class: {row.class_name}</div>
      <div>Ascendancy: {row.ascendancy_name ?? "None"}</div>
      <div>Points used: {row.points_used}</div>
      {sockets > 0 && <div>Jewel sockets: {sockets}</div>}
      {renderSwitch(tooltip)}
      <div>Game Version: {row.version}</div>
    </div>
  );
}

export { SpecTooltip };
