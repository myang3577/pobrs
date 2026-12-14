// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// The effect list is a small local component of the selector.
/* oxlint-disable react/no-multi-comp */

// Tauri `Option<u32>` arguments use JSON null.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { NodeDiffPreview, TreeNodeView } from "../../backend/types";
import { ChoiceList } from "../choices/ChoiceList";
import { ChoicePanel } from "../choices/ChoicePanel";
import type { JSX } from "react";
import { useCallback } from "react";

const NONE = 0;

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

type EffectListProps = Pick<
  MasterySelectorProps,
  "activeEffectId" | "node" | "onSelectEffect" | "previewEffect"
>;

/** The loader of the preview of an effect, when the app can show one. */
function usePreviewLoader(
  nodeId: number,
  previewEffect: MasterySelectorProps["previewEffect"],
): ((id: string) => Promise<NodeDiffPreview>) | undefined {
  const load = useCallback(
    async (id: string): Promise<NodeDiffPreview> => {
      if (previewEffect === undefined) {
        throw new Error("no preview");
      }
      return previewEffect(nodeId, Number(id));
    },
    [nodeId, previewEffect],
  );
  if (previewEffect === undefined) {
    return undefined;
  }
  return load;
}

function EffectList(props: EffectListProps): JSX.Element {
  const { activeEffectId, node, onSelectEffect, previewEffect } = props;
  const preview = usePreviewLoader(node.id, previewEffect);
  if (node.mastery_effects.length === NONE) {
    return <p className="muted">No mastery effects available.</p>;
  }
  return (
    <ChoiceList
      choices={node.mastery_effects.map(({ id, stats }) => ({ id: String(id), lines: stats }))}
      activeId={activeEffectId?.toString()}
      scope={String(node.id)}
      onSelect={(id) => {
        onSelectEffect(node.id, Number(id));
      }}
      preview={preview}
      previewHeading="Reallocating this node will give you"
    />
  );
}

/** Effect picker for a selected allocated mastery passive node. Ctrl+D hides the hover diff. */
function MasterySelector(props: MasterySelectorProps): JSX.Element {
  const { node, activeEffectId, onSelectEffect, onUnallocate, onClose } = props;
  return (
    <ChoicePanel label={`Mastery effects for ${node.name}`} title={node.name} onClose={onClose}>
      <EffectList
        activeEffectId={activeEffectId}
        node={node}
        onSelectEffect={onSelectEffect}
        previewEffect={props.previewEffect}
      />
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
    </ChoicePanel>
  );
}

export { MasterySelector };
