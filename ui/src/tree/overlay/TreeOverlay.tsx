// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { NodeDiffPreview, NodePowerResult, TreeNodeView } from "../../backend/types";
import type { Hover } from "../use-tree-pointer";
import type { JSX } from "react";
import { MasterySelector } from "./MasterySelector";
import type { NodePowerDetail } from "./PowerDetails";
import { PowerReportPanel } from "./PowerReportPanel";
import type { PowerReportState } from "./power-report";
import type { Size } from "../tree-geometry";
import type { TreeAnnotationIndex } from "../draw/annotations";
import { TreeTooltip } from "./TreeTooltip";

interface TreeOverlayProps {
  readonly hover: Hover | undefined;
  readonly containerSize: Size;
  readonly pathLength: number;
  readonly preview: NodeDiffPreview | undefined;
  readonly annotations?: TreeAnnotationIndex | undefined;
  /** The active power heatmap. Its candidates show their power in the tooltip. */
  readonly power?: NodePowerResult | undefined;
  /** The power report drawer. Hidden when `undefined`. */
  readonly report?: PowerReportState | undefined;
  readonly masteryEffects: Readonly<Record<string, number>>;
  readonly selectedMastery: TreeNodeView | undefined;
  readonly onSetMasteryEffect: ((nodeId: number, effectId: number | null) => void) | undefined;
  readonly onUnallocateMastery: (nodeId: number) => void;
  readonly onCloseMastery: () => void;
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
  power: NodePowerResult | undefined,
): NodePowerDetail | undefined {
  const entry = power?.entries.find((each) => each.node_id === hover?.node.id);
  if (power === undefined || entry === undefined) {
    return undefined;
  }
  return { baseline: power.baseline_value, entry, stat: power.stat };
}

/** Tooltip, mastery effect selector, and power report rendered above the passive tree canvas. */
function TreeOverlay({
  hover,
  containerSize,
  pathLength,
  preview,
  annotations,
  power,
  report,
  masteryEffects,
  selectedMastery,
  onSetMasteryEffect,
  onUnallocateMastery,
  onCloseMastery,
}: TreeOverlayProps): JSX.Element {
  return (
    <>
      {hover !== undefined && (
        <TreeTooltip
          hover={hover}
          containerSize={containerSize}
          pathLength={pathLength}
          preview={preview}
          anointed={annotations?.anointed.get(hover.node.id)}
          timeless={annotations?.timeless.get(hover.node.id)}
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
            onUnallocate={onUnallocateMastery}
            onClose={onCloseMastery}
          />
        )}
    </>
  );
}

export { TreeOverlay };
