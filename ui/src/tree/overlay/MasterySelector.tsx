// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri `Option<u32>` arguments use JSON null.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { JSX } from "react";
import type { TreeNodeView } from "../../backend/types";

interface MasterySelectorProps {
  readonly node: TreeNodeView;
  readonly activeEffectId: number | undefined;
  readonly onSelectEffect: (nodeId: number, effectId: number | null) => void;
  readonly onUnallocate: (nodeId: number) => void;
  readonly onClose: () => void;
}

function renderMasteryOptions(
  node: TreeNodeView,
  activeEffectId: number | undefined,
  onSelectEffect: (nodeId: number, effectId: number | null) => void,
): JSX.Element {
  if (node.mastery_effects.length === 0) {
    return <p className="muted">No mastery effects available.</p>;
  }
  return (
    <ul className="mastery-options">
      {node.mastery_effects.map((effect) => {
        const active = activeEffectId === effect.id;
        return (
          <li key={effect.id}>
            <button
              type="button"
              aria-pressed={active}
              className="mastery-option"
              onClick={() => {
                onSelectEffect(node.id, effect.id);
              }}
            >
              {effect.stats.map((line) => (
                <span key={line}>{line}</span>
              ))}
            </button>
          </li>
        );
      })}
    </ul>
  );
}

/** Effect picker for a selected allocated mastery passive node. */
function MasterySelector({
  node,
  activeEffectId,
  onSelectEffect,
  onUnallocate,
  onClose,
}: MasterySelectorProps): JSX.Element {
  return (
    <aside className="mastery-panel" aria-label={`Mastery effects for ${node.name}`}>
      <div className="mastery-panel-head">
        <strong>{node.name}</strong>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
      {renderMasteryOptions(node, activeEffectId, onSelectEffect)}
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
