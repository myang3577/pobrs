// React state types are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { AttributePicker } from "./attributes/AttributePicker";
import type { JSX } from "react";
import type { NodeChoices } from "./tree-choice-edits";
import { NodeNoteModal } from "./notes/NodeNoteModal";
import { TattooPicker } from "./tattoos/TattooPicker";
import { VariantPicker } from "./variants/VariantPicker";
import type { useNodeChoices } from "./use-node-choices";

interface NodeChoicePickersProps {
  readonly choices: NodeChoices | undefined;
  readonly state: ReturnType<typeof useNodeChoices>;
}

/** The open picker of a choice on a passive node. */
function NodeChoicePickers({ choices, state }: NodeChoicePickersProps): JSX.Element {
  const { attribute, note, tattoo, variant } = state;
  const handleSaveNote = choices?.notes?.onSetNote;
  return (
    <>
      {attribute.target !== undefined && (
        <AttributePicker
          options={attribute.unlocked}
          onChoose={attribute.handleChoose}
          onClose={attribute.handleClose}
        />
      )}
      {variant.target !== undefined && (
        <VariantPicker
          key={variant.target.node.id}
          nodeName={variant.target.node.name}
          variants={variant.target.variants}
          chosen={variant.target.chosen}
          onChoose={variant.handleChoose}
          onClose={variant.handleClose}
        />
      )}
      {tattoo.target !== undefined && choices?.tattoos !== undefined && (
        <TattooPicker
          key={tattoo.target.node.id}
          node={tattoo.target.node}
          tattoos={tattoo.target.tattoos}
          choices={choices.tattoos}
          initial={tattoo.rememberedTattoo(tattoo.target.node)}
          showLegacy={tattoo.showLegacy}
          onShowLegacy={tattoo.handleShowLegacy}
          onRemember={tattoo.handleRemember}
          onForget={tattoo.handleForget}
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
