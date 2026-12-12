import { useCallback, useState } from "react";
import { CardLayout } from "../../../card/CardLayout";
import type { CrucibleNode } from "../../../../../backend/types/affixes";
import { CrucibleNodeField } from "./CrucibleNodeField";
import { CruciblePreview } from "./CruciblePreview";
import type { ItemCraftPatch } from "../../../../../backend/types";
import type { JSX } from "react";
import { Modal } from "../../../../../header/modals/Modal";
import { useCrucibleCompare } from "./use-crucible-compare";

const FIRST_NODE_NUMBER = 1;

interface CrucibleDialogProps {
  readonly itemId: number;
  readonly nodes: readonly CrucibleNode[];
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
  readonly close: () => void;
}

function CrucibleDialog({
  itemId,
  nodes,
  disabled,
  onPatch,
  close,
}: CrucibleDialogProps): JSX.Element {
  const [draft, setDraft] = useState<readonly string[]>(() => nodes.map((node) => node.selected));
  const [hovered, setHovered] = useState<string>();
  const compare = useCrucibleCompare(itemId, hovered);
  const onChange = useCallback((index: number, value: string) => {
    setDraft((previous) => previous.with(index, value));
  }, []);
  const apply = useCallback(() => {
    async function submit(): Promise<void> {
      if (await onPatch({ crucible: draft })) {
        close();
      }
    }
    void submit();
  }, [close, draft, onPatch]);
  return (
    <Modal title="Add Crucible Modifier to Item" onClose={close}>
      <CardLayout raw={compare.raw} diffs={compare.diffs}>
        {nodes.map((node, index) => (
          <CrucibleNodeField
            key={`node-${index + FIRST_NODE_NUMBER}`}
            node={node}
            index={index}
            value={draft[index] ?? ""}
            disabled={disabled}
            onChange={onChange}
            onPreview={setHovered}
          />
        ))}
      </CardLayout>
      <CruciblePreview itemId={itemId} selections={draft} />
      <div className="modal-actions">
        <button type="button" onClick={apply} disabled={disabled}>
          Add
        </button>
        <button type="button" onClick={close}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { CrucibleDialog };
