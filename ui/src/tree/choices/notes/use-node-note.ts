import type { TreeNodeView } from "../../../backend/types";
import { useState } from "react";

/** The `PoE` 2 build notes of the nodes and their edit. */
interface NoteChoices {
  /** The note of each node, by node ID. */
  readonly notes: Readonly<Record<string, string>>;
  /** Sets the note of a node. An empty note removes it. */
  readonly onSetNote: (nodeId: number, text: string) => void;
}

interface NodeNoteState {
  /** The node whose note the editor shows. */
  readonly target: TreeNodeView | undefined;
  /** Opens the editor of the node. Returns `false` when the game has no notes. */
  readonly handleOpen: (node: TreeNodeView) => boolean;
  readonly handleClose: () => void;
}

function targetOf(
  choices: NoteChoices | undefined,
  target: TreeNodeView | undefined,
): TreeNodeView | undefined {
  if (choices === undefined) {
    return undefined;
  }
  return target;
}

/** The note editor that Shift+right-click opens, like upstream `PoE` 2 `PassiveTreeView.lua`. */
function useNodeNote(choices: NoteChoices | undefined): NodeNoteState {
  const [target, setTarget] = useState<TreeNodeView>();
  return {
    handleClose: () => {
      setTarget(undefined);
    },
    handleOpen: (node) => {
      if (choices === undefined) {
        return false;
      }
      setTarget(node);
      return true;
    },
    target: targetOf(choices, target),
  };
}

export { useNodeNote };
export type { NoteChoices };
