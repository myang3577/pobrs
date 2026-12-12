// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ComponentProps, JSX } from "react";
import type { Game, GemView } from "../../../backend/types";
import { GemRow } from "./GemRow";
import type { PlannerNoteEdits } from "../../../shared/planner-note/use-planner-note";
import { usePlannerNoteEditor } from "../../../shared/planner-note/use-planner-note";
import { withKeys } from "../../../shared/with-keys";

type GemRowHandlers = Pick<
  ComponentProps<typeof GemRow>,
  "onRemoveGem" | "onSetGemSkillPart" | "onToggleGem" | "onUpdateGem"
>;
type EditNote = NonNullable<ComponentProps<typeof GemRow>["onEditNote"]>;

interface GemListProps extends GemRowHandlers {
  readonly game: Game;
  readonly gems: readonly GemView[];
  readonly groupIndex: number;
  /** The edits of the build planner notes. Without them, gems have no note editor. */
  readonly noteEdits?: PlannerNoteEdits | undefined;
}

/**
 * Opens the note editor of a gem, for a `PoE` 2 build with note edits. Only `PoE` 2 builds have
 * build planner notes.
 */
function noteHandler(
  props: GemListProps,
  edit: ReturnType<typeof usePlannerNoteEditor>["edit"],
): EditNote | undefined {
  if (props.noteEdits === undefined || props.game !== "poe2") {
    return undefined;
  }
  return (groupIndex, gemIndex) => {
    const name = props.gems[gemIndex]?.name_spec ?? "";
    edit({ gem_index: gemIndex, group_index: groupIndex, kind: "gem" }, `Note: ${name}`);
  };
}

/** The gems of a skill group, one row each, and the note editor of a gem. */
function GemList(props: GemListProps): JSX.Element {
  const { game, gems, groupIndex } = props;
  const notes = usePlannerNoteEditor(props.noteEdits);
  const handleEditNote = noteHandler(props, notes.edit);
  return (
    <>
      <ul>
        {withKeys(gems, (gem) => gem.name_spec).map(({ key, item: gem }, gemIndex) => (
          <GemRow
            key={key}
            game={game}
            gem={gem}
            groupIndex={groupIndex}
            gemIndex={gemIndex}
            onToggleGem={props.onToggleGem}
            onUpdateGem={props.onUpdateGem}
            onSetGemSkillPart={props.onSetGemSkillPart}
            onRemoveGem={props.onRemoveGem}
            onEditNote={handleEditNote}
          />
        ))}
      </ul>
      {notes.element}
    </>
  );
}

export { GemList };
