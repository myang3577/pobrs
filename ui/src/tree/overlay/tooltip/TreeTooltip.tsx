// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Dispatch, JSX, RefObject, SetStateAction } from "react";
import { renderNodeBody, renderStartDistance } from "./node-body";
import { useLayoutEffect, useRef, useState } from "react";
import { ComparedJewel } from "./ComparedJewel";
import { ItemCard } from "../../../tabs/items/card/ItemCard";
import { NodeDiffSections } from "./NodeDiffSections";
import { PassiveTooltipHeader } from "../../../assets/ui-art/PassiveTooltipHeader";
import type { Size } from "../../tree-geometry";
import { TimelessDetails } from "./TimelessDetails";
import type { TreeTooltipProps } from "./tooltip-props";
import { clampTooltipPosition } from "../../tree-geometry";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };
const SOCKET_JEWEL_CHANGE_TIP = "Right-click socket to change jewel · Hold Shift/Ctrl to hide";
const SOCKET_JEWEL_HIDE_TIP = "Hold Shift/Ctrl to hide";

function updateTooltipSize(
  element: HTMLDivElement,
  setTipSize: Dispatch<SetStateAction<Size>>,
): void {
  if (element.offsetWidth <= 0 || element.offsetHeight <= 0) {
    return;
  }
  const next = { height: element.offsetHeight, width: element.offsetWidth };
  setTipSize((prev) => {
    if (prev.width === next.width && prev.height === next.height) {
      return prev;
    }
    return next;
  });
}

function useTooltipSize(tipRef: RefObject<HTMLDivElement | null>, props: TreeTooltipProps): Size {
  const [tipSize, setTipSize] = useState<Size>(FALLBACK_TIP_SIZE);
  const isJewelCard = props.hover.node.kind === "socket" && props.socketedJewel !== undefined;
  useLayoutEffect(() => {
    const element = tipRef.current;
    if (element === null) {
      return;
    }
    updateTooltipSize(element, setTipSize);
  }, [
    tipRef,
    props.hover.node.id,
    props.pathLength,
    props.preview,
    props.alone,
    props.socketedJewel,
    props.isAllocatedSocket,
    props.canEditJewel,
    props.masteryEffectStats,
    props.takenMasteryEffectIds,
    props.anointed,
    props.timeless,
    props.power,
  ]);
  useLayoutEffect(() => {
    const element = tipRef.current;
    if (element === null || typeof ResizeObserver === "undefined") {
      return (): void => {
        // ResizeObserver is unavailable or tooltip is unmounted.
      };
    }
    const observer = new ResizeObserver(() => {
      updateTooltipSize(element, setTipSize);
    });
    observer.observe(element);
    return (): void => {
      observer.disconnect();
    };
  }, [tipRef, isJewelCard]);
  return tipSize;
}

function socketJewelTip(canEditJewel: boolean | undefined): string {
  if (canEditJewel === true) {
    return SOCKET_JEWEL_CHANGE_TIP;
  }
  return SOCKET_JEWEL_HIDE_TIP;
}

/** Name, stat lines, path length, and debounced allocation stat diff of the hovered node. */
function TreeTooltip(props: TreeTooltipProps): JSX.Element {
  const { hover, containerSize, preview, socketedJewel, canEditJewel } = props;
  const { masteryEffectStats, timeless } = props;
  const tipRef = useRef<HTMLDivElement>(null);
  const tipSize = useTooltipSize(tipRef, props);
  const pos = clampTooltipPosition(hover.point, tipSize, containerSize);
  const allocatedMastery = masteryEffectStats !== undefined && masteryEffectStats.length > 0;

  if (hover.node.kind === "socket" && socketedJewel !== undefined) {
    return (
      <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
        <div className="tree-tooltip-jewel">
          <ItemCard
            raw={socketedJewel.raw}
            itemId={socketedJewel.id}
            label={`Socketed jewel in ${hover.node.name}`}
          />
        </div>
        <ComparedJewel nodeId={hover.node.id} jewels={props.comparedJewels} own={socketedJewel} />
        <div className="tree-tooltip-body">
          {timeless !== undefined && <TimelessDetails change={timeless} />}
          {renderStartDistance(props.startDistance)}
          <NodeDiffSections
            preview={preview}
            alone={props.alone}
            pathLength={props.pathLength}
            goldPerPoint={props.goldPerPoint}
            ascendancy={hover.node.ascendancy}
          />
          <div className="tree-tooltip-tip">{socketJewelTip(canEditJewel)}</div>
        </div>
      </div>
    );
  }

  return (
    <div ref={tipRef} className="tree-tooltip" role="tooltip" style={pos}>
      <PassiveTooltipHeader node={hover.node} allocatedMastery={allocatedMastery} />
      {renderNodeBody(props)}
      {props.isAllocatedSocket === true && (
        <ComparedJewel nodeId={hover.node.id} jewels={props.comparedJewels} own={undefined} />
      )}
    </div>
  );
}

export { TreeTooltip };
