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
import { TreeTooltip } from "./TreeTooltip";

/** The result of the power heatmap and the label of its stat. */
interface HeatmapPower {
  readonly result: NodePowerResult;
  readonly label: string;
}

interface TreeOverlayProps {
  readonly hover: Hover | undefined;
  readonly containerSize: Size;
  readonly pathLength: number;
  readonly preview: NodeDiffPreview | undefined;
  readonly annotations?: TreeAnnotationIndex | undefined;
  /** Allocated jewel sockets of the active spec. */
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  /** Jewel items of the active build. */
  readonly jewelItems?: readonly JewelItemView[] | undefined;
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

function isHideModifierKey(key: string): boolean {
  return key === "Shift" || key === "Control";
}

/** Tracks whether Shift or Control is held to temporarily hide the passive tree tooltip. */
function useHideTooltipModifier(): boolean {
  const [hidden, setHidden] = useState(false);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (isHideModifierKey(event.key)) {
        setHidden(true);
      }
    }
    function onKeyUp(event: KeyboardEvent): void {
      if (isHideModifierKey(event.key) && !event.shiftKey && !event.ctrlKey) {
        setHidden(false);
      }
    }
    function onBlur(): void {
      setHidden(false);
    }
    globalThis.addEventListener("keydown", onKeyDown);
    globalThis.addEventListener("keyup", onKeyUp);
    globalThis.addEventListener("blur", onBlur);
    return (): void => {
      globalThis.removeEventListener("keydown", onKeyDown);
      globalThis.removeEventListener("keyup", onKeyUp);
      globalThis.removeEventListener("blur", onBlur);
    };
  }, []);

  return hidden;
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
  preview,
  annotations,
  jewelSockets,
  jewelItems,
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
  const tooltipHidden = useHideTooltipModifier();
  const activeSocket = socketForPopover(socketPopover, jewelSockets);

  return (
    <>
      {hover !== undefined && !tooltipHidden && socketPopover === undefined && (
        <TreeTooltip
          hover={hover}
          containerSize={containerSize}
          pathLength={pathLength}
          preview={preview}
          socketedJewel={hoveredSocketedJewel(hover, jewelSockets, jewelItems)}
          isAllocatedSocket={isHoveredAllocatedSocket(hover, jewelSockets)}
          canEditJewel={onSetTreeJewel !== undefined}
          anointed={annotations?.anointed.get(hover.node.id)}
          timeless={annotations?.timeless.get(hover.node.id)}
          startDistance={annotations?.startDistance.get(hover.node.id)}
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
