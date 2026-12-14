// Canvas geometry constants match upstream `CalcBreakdownControl.lua:633-652`.
/* oxlint-disable eslint/no-magic-numbers, typescript/prefer-readonly-parameter-types */

import { useEffect, useMemo, useRef } from "react";
import type { JSX } from "react";
import type { TreeGraphView } from "../../../../backend/types";

interface PassiveNodePreviewProps {
  readonly nodeId: number;
  readonly tree: TreeGraphView | undefined;
  readonly allocatedNodes: readonly number[];
}

type TreeNode = TreeGraphView["nodes"][number];

interface PreviewDrawContext {
  readonly ctx: CanvasRenderingContext2D;
  readonly tree: TreeGraphView;
  readonly nodeMap: ReadonlyMap<number, TreeNode>;
  readonly allocated: ReadonlySet<number>;
  readonly target: TreeNode;
}

const SIZE = 300;
const HALF = SIZE / 2;
const VIEW_RADIUS = 1200;
const SCALE = HALF / VIEW_RADIUS;
const CULL_RADIUS = VIEW_RADIUS * 1.25;

function toCanvasX(worldX: number, centerX: number): number {
  return HALF + (worldX - centerX) * SCALE;
}

function toCanvasY(worldY: number, centerY: number): number {
  return HALF + (worldY - centerY) * SCALE;
}

function isInPreviewRange(node: TreeNode, target: TreeNode): boolean {
  return Math.abs(node.x - target.x) <= CULL_RADIUS && Math.abs(node.y - target.y) <= CULL_RADIUS;
}

function nodeRadius(kind: TreeNode["kind"]): number {
  if (kind === "keystone") {
    return 6;
  }
  if (kind === "notable") {
    return 4.5;
  }
  return 3;
}

function styleForAllocation(allocated: boolean, fallback: string): string {
  if (allocated) {
    return "#d4af37";
  }
  return fallback;
}

function edgeWidth(bothAllocated: boolean): number {
  if (bothAllocated) {
    return 2;
  }
  return 1;
}

function drawPreviewEdge(draw: PreviewDrawContext, startNode: TreeNode, endNode: TreeNode): void {
  const { allocated, ctx, target } = draw;
  const bothAlloc = allocated.has(startNode.id) && allocated.has(endNode.id);
  ctx.strokeStyle = styleForAllocation(bothAlloc, "#445066");
  ctx.lineWidth = edgeWidth(bothAlloc);
  ctx.beginPath();
  ctx.moveTo(toCanvasX(startNode.x, target.x), toCanvasY(startNode.y, target.y));
  ctx.lineTo(toCanvasX(endNode.x, target.x), toCanvasY(endNode.y, target.y));
  ctx.stroke();
}

function drawPreviewEdges(draw: PreviewDrawContext): void {
  for (const [fromId, toId] of draw.tree.edges) {
    const startNode = draw.nodeMap.get(fromId);
    const endNode = draw.nodeMap.get(toId);
    if (
      startNode !== undefined &&
      endNode !== undefined &&
      (isInPreviewRange(startNode, draw.target) || isInPreviewRange(endNode, draw.target))
    ) {
      drawPreviewEdge(draw, startNode, endNode);
    }
  }
}

function drawPreviewNodes(draw: PreviewDrawContext): void {
  const { allocated, ctx, target, tree } = draw;
  for (const node of tree.nodes) {
    if (isInPreviewRange(node, target)) {
      ctx.fillStyle = styleForAllocation(allocated.has(node.id), "#6c7a96");
      ctx.beginPath();
      ctx.arc(
        toCanvasX(node.x, target.x),
        toCanvasY(node.y, target.y),
        nodeRadius(node.kind),
        0,
        Math.PI * 2,
      );
      ctx.fill();
    }
  }
}

function drawPreviewCanvas(draw: PreviewDrawContext): void {
  draw.ctx.fillStyle = "#0b0d12";
  draw.ctx.fillRect(0, 0, SIZE, SIZE);
  drawPreviewEdges(draw);
  drawPreviewNodes(draw);
  draw.ctx.strokeStyle = "#ff2020";
  draw.ctx.lineWidth = 2.5;
  draw.ctx.beginPath();
  draw.ctx.arc(HALF, HALF, 15, 0, Math.PI * 2);
  draw.ctx.stroke();
}

/**
 * 300×300 passive tree mini-preview centered on a passive node with a red highlight ring
 * (`CalcBreakdownControl.lua:633-652`).
 */
function PassiveNodePreview({
  nodeId,
  tree,
  allocatedNodes,
}: PassiveNodePreviewProps): JSX.Element | undefined {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const nodeMap = useMemo(() => {
    const map = new Map<number, TreeNode>();
    if (tree !== undefined) {
      for (const node of tree.nodes) {
        map.set(node.id, node);
      }
    }
    return map;
  }, [tree]);
  const target = nodeMap.get(nodeId);
  const allocated = useMemo(() => new Set(allocatedNodes), [allocatedNodes]);

  useEffect(() => {
    const ctx = canvasRef.current?.getContext("2d");
    if (ctx !== null && ctx !== undefined && target !== undefined && tree !== undefined) {
      drawPreviewCanvas({ allocated, ctx, nodeMap, target, tree });
    }
  }, [allocated, nodeMap, target, tree]);

  if (target === undefined) {
    return undefined;
  }

  return (
    <div
      className="passive-node-preview"
      role="tooltip"
      aria-label={`Passive node: ${target.name}`}
    >
      <canvas ref={canvasRef} width={SIZE} height={SIZE} className="passive-node-preview-canvas" />
      <div className="passive-node-preview-label">{target.name}</div>
    </div>
  );
}

export { PassiveNodePreview };
