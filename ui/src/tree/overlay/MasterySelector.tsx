// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// A short ternary picks the heading of the stat change.
/* oxlint-disable eslint/no-ternary */

import type { NodeDiffPreview, TreeNodeView } from "../../backend/types";
import { ChoiceList } from "../choices/ChoiceList";
import type { JSX } from "react";
import { Modal } from "../../header/modals/Modal";
import { useCallback } from "react";

const NONE = 0;

interface MasterySelectorProps {
  readonly node: TreeNodeView;
  /** Whether the build has the mastery. The stat change then replaces its effect. */
  readonly allocated: boolean;
  readonly activeEffectId: number | undefined;
  /** The effects that other masteries of the build have. */
  readonly takenEffectIds: readonly number[];
  readonly onSelectEffect: (nodeId: number, effectId: number) => void;
  readonly previewEffect?:
    | ((nodeId: number, effectId: number) => Promise<NodeDiffPreview>)
    | undefined;
  readonly onClose: () => void;
}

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

/**
 * The mastery popup of upstream `TreeTab:OpenMasteryPopup`: the effects that no other mastery
 * has, as `stat / stat` lines, and Cancel. A click chooses an effect; a hover shows its stat
 * change. Upstream opens no popup when no effect is left.
 */
function MasterySelector(props: MasterySelectorProps): JSX.Element | undefined {
  const { node, allocated, activeEffectId, takenEffectIds, onSelectEffect, onClose } = props;
  const preview = usePreviewLoader(node.id, props.previewEffect);
  const effects = node.mastery_effects.filter(({ id }) => !takenEffectIds.includes(id));
  if (effects.length === NONE) {
    return undefined;
  }
  return (
    <Modal title={node.name} onClose={onClose} closeButton={false}>
      <ChoiceList
        choices={effects.map(({ id, stats }) => ({ id: String(id), lines: [stats.join(" / ")] }))}
        activeId={activeEffectId?.toString()}
        scope={String(node.id)}
        onSelect={(id) => {
          onSelectEffect(node.id, Number(id));
        }}
        preview={preview}
        previewHeading={
          allocated ? "Reallocating this node will give you" : "Allocating this node will give you"
        }
      />
      <div className="modal-actions">
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { MasterySelector };
