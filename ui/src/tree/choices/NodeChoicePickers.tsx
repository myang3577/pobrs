// React state types are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { AttributePicker } from "./attributes/AttributePicker";
import type { JSX } from "react";
import type { NodeChoices } from "./tree-choice-edits";
import { NodeNoteModal } from "./notes/NodeNoteModal";
import { TattooPicker } from "./TattooPicker";
import type { useNodeChoices } from "./use-node-choices";

interface NodeChoicePickersProps {
  readonly choices: NodeChoices | undefined;
  readonly state: ReturnType<typeof useNodeChoices>;
}

/** The open picker of a choice on a passive node. */
function NodeChoicePickers({ choices, state }: NodeChoicePickersProps): JSX.Element {
  const { attribute, note, tattoo } = state;
  const handleSaveNote = choices?.notes?.onSetNote;
  return (
    <>
      {attribute.target !== undefined && (
        <AttributePicker onChoose={attribute.handleChoose} onClose={attribute.handleClose} />
      )}
      {tattoo.target !== undefined && choices?.tattoos !== undefined && (
        <TattooPicker
          key={tattoo.target.node.id}
          node={tattoo.target.node}
          tattoos={tattoo.target.tattoos}
          choices={choices.tattoos}
          onClose={tattoo.handleClose}
        />
      )}
      {note.target !== undefined &&
        choices?.notes !== undefined &&
        handleSaveNote !== undefined && (
          <NodeNoteModal
            key={note.target.id}
            nodeName={note.target.name}
            initial={choices.notes.notes[String(note.target.id)]}
            nodeId={note.target.id}
            onSave={handleSaveNote}
            onClose={note.handleClose}
          />
        )}
    </>
  );
}

export { NodeChoicePickers };
