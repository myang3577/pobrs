// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Tauri `Option<u32>` arguments use JSON null for an empty jewel socket.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ComponentProps, JSX } from "react";
import type {
  JewelItemView,
  NodeDiffPreview,
  NodePowerResult,
  TreeJewelSocketView,
  TreeNodeView,
} from "../../backend/types";
import { useEffect, useState } from "react";
import type { Hover } from "../pointer/use-tree-pointer";
import { MasterySelector } from "./MasterySelector";
import type { NodePowerDetail } from "./power/PowerDetails";
import { PowerReportPanel } from "./power/PowerReportPanel";
import type { Size } from "../tree-geometry";
import { SocketJewelPopover } from "./tools/SocketJewelPopover";
import type { SocketPopoverTarget } from "./tools/SocketJewelPopover";
import type { TreeAnnotationIndex } from "../draw/annotations";
import { TreeTooltip } from "./tooltip/TreeTooltip";

/** The result of the power heatmap and the label of its stat. */
interface HeatmapPower {
  readonly result: NodePowerResult;
  readonly label: string;
}

interface TreeOverlayProps {
  readonly hover: Hover | undefined;
  readonly containerSize: Size;
  readonly pathLength: number;
  /** The nodes of the Shift trace. `undefined` when the user does not trace. */
  readonly trace?: readonly number[] | undefined;
  readonly preview: NodeDiffPreview | undefined;
  /** The stat change of the hovered node alone. */
  readonly alone?: NodeDiffPreview | undefined;
  /** The gold to refund one passive point at the character level. */
  readonly goldPerPoint?: number | undefined;
  /** The `PoE` 2 build notes by node ID. Absent in `PoE` 1. */
  readonly notes?: Readonly<Record<string, string>> | undefined;
  readonly annotations?: TreeAnnotationIndex | undefined;
  /** Allocated jewel sockets of the active spec. */
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  /** Jewel items of the active build. */
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  readonly comparedJewels?: ComponentProps<typeof TreeTooltip>["comparedJewels"];
  /** The active power heatmap. Its nodes show their power in the tooltip. */
  readonly power?: HeatmapPower | undefined;
  /** The power report drawer. Hidden when `undefined`. */
  readonly report?: ComponentProps<typeof PowerReportPanel>["report"] | undefined;
  readonly masteryEffects: Readonly<Record<string, number>>;
  readonly selectedMastery: TreeNodeView | undefined;
  readonly onSetMasteryEffect: ((nodeId: number, effectId: number | null) => void) | undefined;
  readonly previewMasteryEffect?:
    | ((nodeId: number, effectId: number) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onUnallocateMastery: (nodeId: number) => void;
  readonly onCloseMastery: () => void;
  /** Right-clicked allocated jewel socket popover, if open. */
  readonly socketPopover?: SocketPopoverTarget | undefined;
  readonly onSetTreeJewel?: ((nodeId: number, itemId: number | null) => void) | undefined;
  readonly onCloseSocketPopover?: (() => void) | undefined;
}

interface HeldModifiers {
  readonly ctrl: boolean;
  readonly shift: boolean;
}

const NO_MODIFIERS: HeldModifiers = { ctrl: false, shift: false };

/**
 * Tracks Shift and Control. Like upstream, Ctrl hides the tooltip of any node and Shift hides the
 * tooltip of a jewel socket; a Shift trace keeps the tooltips of the other nodes.
 */
function useHideTooltipModifier(): HeldModifiers {
  const [held, setHeld] = useState(NO_MODIFIERS);

  useEffect(() => {
    function onKey(event: KeyboardEvent): void {
      const next = { ctrl: event.ctrlKey, shift: event.shiftKey };
      setHeld((prev) => {
        if (prev.ctrl === next.ctrl && prev.shift === next.shift) {
          return prev;
        }
        return next;
      });
    }
    function onBlur(): void {
      setHeld(NO_MODIFIERS);
    }
    globalThis.addEventListener("keydown", onKey);
    globalThis.addEventListener("keyup", onKey);
    globalThis.addEventListener("blur", onBlur);
    return (): void => {
      globalThis.removeEventListener("keydown", onKey);
      globalThis.removeEventListener("keyup", onKey);
      globalThis.removeEventListener("blur", onBlur);
    };
  }, []);

  return held;
}

function isTooltipHidden(hover: Hover, held: HeldModifiers): boolean {
  return held.ctrl || (held.shift && hover.node.kind === "socket");
}

/** The note of the hovered node. `undefined` in a game without notes. */
function noteOf(
  hover: Hover,
  notes: Readonly<Record<string, string>> | undefined,
): { readonly text: string | undefined } | undefined {
  if (notes === undefined) {
    return undefined;
  }
  return { text: notes[String(hover.node.id)] };
}

/** The length of the trace when the hovered node is part of it. */
function tracedCount(hover: Hover, trace: readonly number[] | undefined): number | undefined {
  if (trace === undefined || !trace.includes(hover.node.id)) {
    return undefined;
  }
  return trace.length;
}

function hoveredMasteryStats(
  hover: Hover | undefined,
  masteryEffects: Readonly<Record<string, number>>,
): readonly string[] | undefined {
  const hoverNode = hover?.node;
  if (hoverNode === undefined || hoverNode.kind !== "mastery") {
    return undefined;
  }
  const effectId = masteryEffects[String(hoverNode.id)];
  if (effectId === undefined) {
    return undefined;
  }
  return hoverNode.mastery_effects.find((effect) => effect.id === effectId)?.stats;
}

function takenOtherMasteryIds(
  hover: Hover | undefined,
  masteryEffects: Readonly<Record<string, number>>,
): readonly number[] | undefined {
  const hoverNode = hover?.node;
  if (hoverNode === undefined || hoverNode.kind !== "mastery") {
    return undefined;
  }
  const hoverKey = String(hoverNode.id);
  return Object.entries(masteryEffects)
    .filter(([nodeId]) => nodeId !== hoverKey)
    .map(([, effectId]) => effectId);
}

function hoveredPower(
  hover: Hover | undefined,
  power: HeatmapPower | undefined,
): NodePowerDetail | undefined {
  // A mastery shows its best effect.
  const [entry] = (power?.result.entries ?? [])
    .filter((each) => each.node_id === hover?.node.id)
    .toSorted((left, right) => right.power - left.power);
  if (power === undefined || entry === undefined) {
    return undefined;
  }
  return { entry, label: power.label };
}

function hoveredSocketedJewel(
  hover: Hover | undefined,
  jewelSockets: readonly TreeJewelSocketView[] | undefined,
  jewelItems: readonly JewelItemView[] | undefined,
): JewelItemView | undefined {
  if (hover?.node.kind !== "socket" || jewelSockets === undefined || jewelItems === undefined) {
    return undefined;
  }
  const socket = jewelSockets.find((entry) => entry.node_id === hover.node.id);
  if (socket === undefined || socket.item_id === null) {
    return undefined;
  }
  return jewelItems.find((item) => item.id === socket.item_id);
}

function isHoveredAllocatedSocket(
  hover: Hover | undefined,
  jewelSockets: readonly TreeJewelSocketView[] | undefined,
): boolean {
  if (hover?.node.kind !== "socket" || jewelSockets === undefined) {
    return false;
  }
  return jewelSockets.some((entry) => entry.node_id === hover.node.id);
}

const NO_JEWEL_ITEMS: readonly JewelItemView[] = [];

function socketForPopover(
  popover: SocketPopoverTarget | undefined,
  jewelSockets: readonly TreeJewelSocketView[] | undefined,
): TreeJewelSocketView | undefined {
  if (popover === undefined || jewelSockets === undefined) {
    return undefined;
  }
  return jewelSockets.find((entry) => entry.node_id === popover.node.id);
}

/**
 * Tooltip, mastery effect selector, socket jewel picker, and power report above the tree canvas.
 */
function TreeOverlay({
  hover,
  containerSize,
  pathLength,
  trace,
  preview,
  alone,
  goldPerPoint,
  notes,
  annotations,
  jewelSockets,
  jewelItems,
  comparedJewels,
  power,
  report,
  masteryEffects,
  selectedMastery,
  onSetMasteryEffect,
  previewMasteryEffect,
  onUnallocateMastery,
  onCloseMastery,
  socketPopover,
  onSetTreeJewel,
  onCloseSocketPopover,
}: TreeOverlayProps): JSX.Element {
  const held = useHideTooltipModifier();
  const activeSocket = socketForPopover(socketPopover, jewelSockets);

  return (
    <>
      {hover !== undefined && !isTooltipHidden(hover, held) && socketPopover === undefined && (
        <TreeTooltip
          hover={hover}
          containerSize={containerSize}
          pathLength={pathLength}
          tracedNodes={tracedCount(hover, trace)}
          preview={preview}
          alone={alone}
          goldPerPoint={goldPerPoint}
          note={noteOf(hover, notes)}
          socketedJewel={hoveredSocketedJewel(hover, jewelSockets, jewelItems)}
          isAllocatedSocket={isHoveredAllocatedSocket(hover, jewelSockets)}
          comparedJewels={comparedJewels}
          canEditJewel={onSetTreeJewel !== undefined}
          anointed={annotations?.anointed.get(hover.node.id)}
          timeless={annotations?.timeless.get(hover.node.id)}
          startDistance={annotations?.startDistance.get(hover.node.id)}
          thresholdAttributes={annotations?.thresholds.get(hover.node.id)}
          masteryEffectStats={hoveredMasteryStats(hover, masteryEffects)}
          takenMasteryEffectIds={takenOtherMasteryIds(hover, masteryEffects)}
          power={hoveredPower(hover, power)}
        />
      )}
      {report !== undefined && <PowerReportPanel report={report} />}
      {selectedMastery !== undefined &&
        selectedMastery.kind === "mastery" &&
        onSetMasteryEffect !== undefined && (
          <MasterySelector
            node={selectedMastery}
            activeEffectId={masteryEffects[String(selectedMastery.id)]}
            onSelectEffect={onSetMasteryEffect}
            previewEffect={previewMasteryEffect}
            onUnallocate={onUnallocateMastery}
            onClose={onCloseMastery}
          />
        )}
      {socketPopover !== undefined &&
        onSetTreeJewel !== undefined &&
        onCloseSocketPopover !== undefined && (
          <SocketJewelPopover
            target={socketPopover}
            containerSize={containerSize}
            activeItemId={activeSocket?.item_id ?? null}
            activeItemTitle={activeSocket?.item_title}
            items={jewelItems ?? NO_JEWEL_ITEMS}
            onSelectJewel={onSetTreeJewel}
            onClose={onCloseSocketPopover}
          />
        )}
    </>
  );
}

export { TreeOverlay };
