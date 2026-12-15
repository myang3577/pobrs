// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CSSProperties, Dispatch, JSX, RefObject, SetStateAction } from "react";
import type { MasteryEffectView, TreeNodeView } from "../../../backend/types";
import { clampTooltipPosition, tooltipMaxHeight } from "../../tree-geometry";
import { renderAllocatedSocket, renderComparedSocket } from "./socket/socket-tooltip";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { GrantedSkills } from "./GrantedSkills";
import type { MasteryEffects } from "./node-body";
import { PassiveTooltipHeader } from "../../../assets/ui-art/PassiveTooltipHeader";
import type { Size } from "../../tree-geometry";
import type { TreeTooltipProps } from "./tooltip-props";
import { renderNodeBody } from "./node-body";
import { timelessNode } from "./timeless-node";
import { useTooltipColumns } from "./layout/tooltip-columns";

const FALLBACK_TIP_SIZE: Size = { height: 120, width: 280 };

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
    props.masteryEffect,
    props.comparedMasteryEffect,
    props.takenMasteryEffectIds,
    props.timeless,
    props.warnings,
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

function effectOf(node: TreeNodeView, id: number | undefined): MasteryEffectView | undefined {
  return node.mastery_effects.find((each) => each.id === id);
}

function masteryEffectsOf(node: TreeNodeView, props: TreeTooltipProps): MasteryEffects {
  return {
    comparedEffect: effectOf(node, props.comparedMasteryEffect),
    masteryEffect: effectOf(node, props.masteryEffect),
  };
}

/** The node tooltip, in columns when it is taller than the tree. */
interface NodeTooltipLayout {
  readonly ref: RefObject<HTMLDivElement | null>;
  readonly columns: CSSProperties | undefined;
}

function nodeTooltipClass(columns: CSSProperties | undefined): string {
  if (columns === undefined) {
    return "tree-tooltip";
  }
  return "tree-tooltip tree-tooltip-columns";
}

/** The node tooltip and the box of the skills that the node grants. */
function renderNode(props: TreeTooltipProps, layout: NodeTooltipLayout): JSX.Element {
  const node = timelessNode(props.hover.node, props.timeless);
  const mastery = masteryEffectsOf(node, props);
  return (
    <>
      <div ref={layout.ref} className={nodeTooltipClass(layout.columns)} style={layout.columns}>
        <PassiveTooltipHeader node={node} allocatedMastery={mastery.masteryEffect !== undefined} />
        {renderNodeBody(props, node, mastery)}
      </div>
      <GrantedSkills skills={node.granted_skills} />
    </>
  );
}

function renderContent(props: TreeTooltipProps, layout: NodeTooltipLayout): JSX.Element {
  if (props.hover.node.kind !== "socket") {
    return renderNode(props, layout);
  }
  if (props.isAllocatedSocket === true) {
    return renderAllocatedSocket(props);
  }
  return renderComparedSocket(props) ?? renderNode(props, layout);
}

/**
 * The tooltip of the hovered node, like upstream `PassiveTreeView:AddNodeTooltip`. Like upstream
 * `Tooltip:Draw`, it stays inside the tree: a tooltip taller than the tree goes into columns.
 */
function TreeTooltip(props: TreeTooltipProps): JSX.Element {
  const tipRef = useRef<HTMLDivElement>(null);
  const nodeRef = useRef<HTMLDivElement>(null);
  const { alone, comparedMasteryEffect, masteryEffect, pathLength, preview, tracedNodes } = props;
  const { node } = props.hover;
  // The state that sets the node lines. Each value keeps its identity until the lines change.
  const content = useMemo(
    () => ({ alone, comparedMasteryEffect, masteryEffect, node, pathLength, preview, tracedNodes }),
    [alone, comparedMasteryEffect, masteryEffect, node, pathLength, preview, tracedNodes],
  );
  const columns = useTooltipColumns(nodeRef, tooltipMaxHeight(props.containerSize), content);
  const tipSize = useTooltipSize(tipRef, props);
  const pos = clampTooltipPosition(props.hover.point, tipSize, props.containerSize);
  return (
    <div ref={tipRef} className="tree-tooltip-group" role="tooltip" style={pos}>
      {renderContent(props, { columns, ref: nodeRef })}
    </div>
  );
}

export { TreeTooltip };
