// One node, a node with dependents, and the ascendancy price factor read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import type { NodeDiffPreview } from "../../../backend/types";
import { StatDiffSection } from "../../../shared/StatDiffSection";
import { useShowDiffs } from "../../../shared/diff-visibility/diff-visibility";

/** Upstream charges five times the gold for an ascendancy node. */
const ASCENDANCY_GOLD_FACTOR = 5;

interface NodeDiffSectionsProps {
  /** The change of the click: of the path to the node, or of removing it and its dependents. */
  readonly preview: NodeDiffPreview | undefined;
  /** The change of the node alone. */
  readonly alone: NodeDiffPreview | undefined;
  /** Unallocated points of the path to the node. */
  readonly pathLength: number;
  /** The gold to refund one passive point at the character level. */
  readonly goldPerPoint: number | undefined;
  readonly ascendancy: boolean;
}

interface Section {
  readonly heading: string;
  readonly diff: NodeDiffPreview;
}

function addSections(props: NodeDiffSectionsProps, preview: NodeDiffPreview): readonly Section[] {
  if (props.pathLength <= 1) {
    return [{ diff: preview, heading: "Allocating this node will give you" }];
  }
  const path = {
    diff: preview,
    heading: "Allocating this node and all nodes leading to it will give you",
  };
  if (props.alone === undefined) {
    return [path];
  }
  return [{ diff: props.alone, heading: "Allocating this node will give you" }, path];
}

function removeSections(
  props: NodeDiffSectionsProps,
  preview: NodeDiffPreview,
): readonly Section[] {
  const alone = props.alone ?? preview;
  const first = { diff: alone, heading: "Unallocating this node will give you" };
  if (preview.removed_nodes.length <= 1) {
    return [first];
  }
  return [
    first,
    {
      diff: preview,
      heading: "Unallocating this node and all nodes depending on it will give you",
    },
  ];
}

/** The stat change blocks of upstream `PassiveTreeView:AddNodeTooltip`. */
function sectionsOf(props: NodeDiffSectionsProps): readonly Section[] {
  const { preview } = props;
  if (preview === undefined) {
    return [];
  }
  if (preview.allocated) {
    return addSections(props, preview);
  }
  return removeSections(props, preview);
}

function actionWord(preview: NodeDiffPreview | undefined): string {
  if (preview?.allocated === true) {
    return "allocating";
  }
  return "unallocating";
}

function goldFactorOf(ascendancy: boolean): number {
  if (ascendancy) {
    return ASCENDANCY_GOLD_FACTOR;
  }
  return 1;
}

function formatGold(gold: number): string {
  return gold.toLocaleString("en-US");
}

/** The gold to unallocate the node and the nodes that depend on it, like upstream. */
function renderGold(props: NodeDiffSectionsProps): JSX.Element | undefined {
  const { goldPerPoint, preview } = props;
  // Without game data, the price is zero and upstream has no line.
  if (
    preview === undefined ||
    preview.allocated ||
    goldPerPoint === undefined ||
    goldPerPoint === 0
  ) {
    return undefined;
  }
  const count = preview.removed_nodes.length;
  const price = count * goldPerPoint * goldFactorOf(props.ascendancy);
  const gold = <span className="gold-text">{formatGold(price)} Gold</span>;
  if (count <= 1) {
    return <div className="tree-tooltip-gold">{gold} required to unallocate this node</div>;
  }
  return (
    <div className="tree-tooltip-gold">
      <div>{count} points gained from unallocating these nodes</div>
      <div>{gold} required to unallocate these nodes</div>
    </div>
  );
}

/**
 * The stat change of the node alone and of its path or its dependent nodes, the line when
 * nothing changes, and the gold to unallocate it. Ctrl+D hides the stat changes.
 */
function NodeDiffSections(props: NodeDiffSectionsProps): JSX.Element {
  const showDiffs = useShowDiffs();
  const sections = sectionsOf(props);
  const unchanged =
    showDiffs &&
    sections.length > 0 &&
    sections.every((section) => section.diff.deltas.length === 0);
  return (
    <>
      {sections.map((section) => (
        <StatDiffSection
          key={section.heading}
          heading={section.heading}
          deltas={section.diff.deltas}
          className="tree-diff"
        />
      ))}
      {unchanged && (
        <div className="tree-diff muted">
          No changes from {actionWord(props.preview)} this node.
        </div>
      )}
      {renderGold(props)}
    </>
  );
}

export { NodeDiffSections };
