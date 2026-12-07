// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri `Option<u32>` arguments use JSON null.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { NodeDiffPreview, TreeNodeView } from "../../backend/types";
import { useEffect, useRef, useState } from "react";
import type { JSX } from "react";
import { StatDeltaList } from "../../stats/StatDeltaList";
import { useShowDiffs } from "../../shared/diff-visibility";
import { withKeys } from "../../tabs/with-keys";

const PREVIEW_DEBOUNCE_MS = 80;

interface MasterySelectorProps {
  readonly node: TreeNodeView;
  readonly activeEffectId: number | undefined;
  readonly onSelectEffect: (nodeId: number, effectId: number | null) => void;
  readonly previewEffect?:
    | ((nodeId: number, effectId: number) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onUnallocate: (nodeId: number) => void;
  readonly onClose: () => void;
}

interface MasteryPreviewEntry {
  readonly nodeId: number;
  readonly effectId: number;
  readonly activeEffectId: number | undefined;
  readonly preview: NodeDiffPreview;
}

interface MasteryHoverPreviewOptions {
  readonly nodeId: number;
  readonly activeEffectId: number | undefined;
  readonly hoveredEffectId: number | undefined;
  readonly onPreviewEffect:
    | ((nodeId: number, effectId: number) => Promise<NodeDiffPreview>)
    | undefined;
}

function useMasteryHoverPreview({
  nodeId,
  activeEffectId,
  hoveredEffectId,
  onPreviewEffect,
}: MasteryHoverPreviewOptions): NodeDiffPreview | undefined {
  const showDiffs = useShowDiffs();
  const [entry, setEntry] = useState<MasteryPreviewEntry>();

  useEffect(() => {
    let active = true;
    if (
      !showDiffs ||
      hoveredEffectId === undefined ||
      hoveredEffectId === activeEffectId ||
      onPreviewEffect === undefined
    ) {
      return (): void => {
        active = false;
      };
    }
    const targetEffectId = hoveredEffectId;
    const targetActiveEffectId = activeEffectId;
    const previewFn = onPreviewEffect;
    async function load(): Promise<void> {
      try {
        const next = await previewFn(nodeId, targetEffectId);
        if (active) {
          setEntry({
            activeEffectId: targetActiveEffectId,
            effectId: targetEffectId,
            nodeId,
            preview: next,
          });
        }
      } catch {
        if (active) {
          setEntry(undefined);
        }
      }
    }
    const timer = globalThis.setTimeout(() => {
      void load();
    }, PREVIEW_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [activeEffectId, hoveredEffectId, nodeId, onPreviewEffect, showDiffs]);

  if (
    !showDiffs ||
    hoveredEffectId === undefined ||
    hoveredEffectId === activeEffectId ||
    entry === undefined ||
    entry.nodeId !== nodeId ||
    entry.effectId !== hoveredEffectId ||
    entry.activeEffectId !== activeEffectId
  ) {
    return undefined;
  }
  return entry.preview;
}

interface MasteryOptionsView {
  readonly node: TreeNodeView;
  readonly activeEffectId: number | undefined;
  readonly hoveredEffectId: number | undefined;
  readonly preview: NodeDiffPreview | undefined;
  readonly onHover: (effectId: number | undefined) => void;
  readonly onSelectEffect: (nodeId: number, effectId: number | null) => void;
}

function clearIfMatches(current: number | undefined, effectId: number): number | undefined {
  if (current === effectId) {
    return undefined;
  }
  return current;
}

function renderMasteryOptions(view: MasteryOptionsView): JSX.Element {
  const { node, activeEffectId, hoveredEffectId, preview, onHover, onSelectEffect } = view;
  if (node.mastery_effects.length === 0) {
    return <p className="muted">No mastery effects available.</p>;
  }
  return (
    <ul className="mastery-options">
      {node.mastery_effects.map((effect) => {
        const active = activeEffectId === effect.id;
        const showPreview =
          hoveredEffectId === effect.id && preview !== undefined && preview.deltas.length > 0;
        return (
          <li key={effect.id}>
            <button
              type="button"
              aria-pressed={active}
              className="mastery-option"
              onMouseEnter={() => {
                onHover(effect.id);
              }}
              onMouseLeave={() => {
                onHover(clearIfMatches(hoveredEffectId, effect.id));
              }}
              onFocus={() => {
                onHover(effect.id);
              }}
              onBlur={() => {
                onHover(clearIfMatches(hoveredEffectId, effect.id));
              }}
              onClick={() => {
                onSelectEffect(node.id, effect.id);
              }}
            >
              {withKeys(effect.stats, (line) => `${effect.id}-${line}`).map(
                ({ item: line, key }) => (
                  <span key={key}>{line}</span>
                ),
              )}
            </button>
            {showPreview && (
              <div className="mastery-option-preview">
                <StatDeltaList deltas={preview.deltas} />
              </div>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** True when an open dialog already handles this Escape key press. */
function isHandledByDialog(event: KeyboardEvent): boolean {
  if (event.defaultPrevented) {
    return true;
  }
  let origin = document.activeElement;
  if (event.target instanceof Element) {
    origin = event.target;
  }
  if (origin === null) {
    return false;
  }
  return origin.closest('[role="dialog"]') !== null;
}

/** Effect picker for a selected allocated mastery passive node. Ctrl+D hides the hover diff. */
function MasterySelector({
  node,
  activeEffectId,
  onSelectEffect,
  previewEffect,
  onUnallocate,
  onClose,
}: MasterySelectorProps): JSX.Element {
  const onCloseRef = useRef(onClose);
  const [hoveredEffectId, setHoveredEffectId] = useState<number>();
  const preview = useMasteryHoverPreview({
    activeEffectId,
    hoveredEffectId,
    nodeId: node.id,
    onPreviewEffect: previewEffect,
  });

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape" && !isHandledByDialog(event)) {
        onCloseRef.current();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  return (
    <aside className="mastery-panel" aria-label={`Mastery effects for ${node.name}`}>
      <div className="mastery-panel-head">
        <strong>{node.name}</strong>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
      {renderMasteryOptions({
        activeEffectId,
        hoveredEffectId,
        node,
        onHover: setHoveredEffectId,
        onSelectEffect,
        preview,
      })}
      <div className="mastery-panel-actions">
        {activeEffectId !== undefined && (
          <button
            type="button"
            onClick={() => {
              onSelectEffect(node.id, null);
            }}
          >
            Clear effect
          </button>
        )}
        <button
          type="button"
          onClick={() => {
            onUnallocate(node.id);
          }}
        >
          Unallocate mastery
        </button>
      </div>
    </aside>
  );
}

export { MasterySelector };
