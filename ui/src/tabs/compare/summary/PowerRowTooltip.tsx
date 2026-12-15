// Hover/focus tooltip for Compare Power Report `Tree` and `Item` rows
// (`ComparePowerReportListControl:AddValueTooltip`).

// Props and nodes are read-only view models.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  ComparePowerRow,
  TreeGraphView,
  TreeNodeView,
} from "../../../backend/types";
import type { CSSProperties, JSX } from "react";
import { ItemCard } from "../../items/card/ItemCard";
import { PassiveTooltipHeader } from "../../../assets/ui-art/PassiveTooltipHeader";
import { withKeys } from "../../../shared/with-keys";

interface PowerRowTooltipProps {
  readonly row: ComparePowerRow;
  /** The fixed position at the pointer or the focused name. */
  readonly position: CSSProperties;
  readonly compared: BuildView;
  readonly tree: TreeGraphView | undefined;
}

const EMPTY = 0;

/** Finds the raw item text of a compared item or jewel by its ID. */
function comparedItemRaw(compared: BuildView, itemId: number): string | undefined {
  return (
    compared.all_items.find((item) => item.id === itemId)?.raw ??
    compared.items.find((item) => item.id === itemId)?.raw ??
    compared.jewel_items.find((jewel) => jewel.id === itemId)?.raw
  );
}

function renderNodeTooltip(
  node: TreeNodeView | undefined,
  position: CSSProperties,
): JSX.Element | undefined {
  if (node === undefined) {
    return undefined;
  }
  return (
    <aside
      className="compare-power-tooltip tree-tooltip"
      role="tooltip"
      aria-label={node.name}
      style={position}
    >
      <PassiveTooltipHeader node={node} allocatedMastery={false} />
      <div className="tree-tooltip-body">
        {node.stats.length > EMPTY && (
          <div className="tree-tooltip-stats">
            {withKeys(node.stats, (line) => line).map(({ item, key }) => (
              <div key={key}>{item}</div>
            ))}
          </div>
        )}
        {node.reminder_text !== undefined && node.reminder_text.length > EMPTY && (
          <div className="tree-tooltip-reminder">
            {withKeys(node.reminder_text, (line) => line).map(({ item, key }) => (
              <div key={key}>{item}</div>
            ))}
          </div>
        )}
      </div>
    </aside>
  );
}

function renderItemTooltip(
  raw: string | undefined,
  name: string,
  position: CSSProperties,
): JSX.Element | undefined {
  if (raw === undefined) {
    return undefined;
  }
  return (
    <aside className="compare-power-tooltip" role="tooltip" aria-label={name} style={position}>
      <ItemCard raw={raw} label={name} />
    </aside>
  );
}

/** Renders a passive node card for a `Tree` row or an item card for an `Item` row. */
function PowerRowTooltip({
  row,
  position,
  compared,
  tree,
}: PowerRowTooltipProps): JSX.Element | undefined {
  if (row.category === "tree" && row.node_id !== null) {
    const node = tree?.nodes.find((candidate) => candidate.id === row.node_id);
    return renderNodeTooltip(node, position);
  }
  if (row.category === "item" && row.item_id !== null) {
    return renderItemTooltip(comparedItemRaw(compared, row.item_id), row.name, position);
  }
  return undefined;
}

export { PowerRowTooltip };
