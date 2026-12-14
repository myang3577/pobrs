// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { ComponentProps, JSX } from "react";
import type { Game, GemView, GroupGemStates } from "../../../backend/types";
import { useCallback, useState } from "react";
import { GemRow } from "./GemRow";
import type { GemSlotSource } from "../gem-select/GemNameCell";
import type { PlannerNoteEdits } from "../../../shared/planner-note/use-planner-note";
import { supportHighlight } from "./support-highlight";
import { usePlannerNoteEditor } from "../../../shared/planner-note/use-planner-note";

type GemRowHandlers = Pick<
  ComponentProps<typeof GemRow>,
  "onRemoveGem" | "onToggleGem" | "onUpdateGem"
>;
type EditNote = NonNullable<ComponentProps<typeof GemRow>["onEditNote"]>;

interface GemListProps extends GemRowHandlers {
  readonly game: Game;
  readonly source: GemSlotSource;
  readonly groupTitle: string;
  readonly gems: readonly GemView[];
  readonly groupIndex: number;
  /** Whether each gem is in a socket of its color (`PoE` 1). */
  readonly socketMatches: readonly boolean[];
  /** The gem states of the group, for the support highlight. */
  readonly states: GroupGemStates | undefined;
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

/**
 * The indexes of the gem slots of `gems`: one for each gem, and the slot after them. The
 * rows have the slot index as key, as upstream keeps one gem combobox for each slot
 * (`gemSlots[index]`). A replaced or added gem keeps the combobox of its slot and its focus.
 */
function slotIndexes(gems: readonly GemView[]): number[] {
  return [...gems.keys(), gems.length];
}

/**
 * The gem slots of the selected group under the upstream column headers, and the slot after the
 * last gem, which adds a gem.
 */
function GemList(props: GemListProps): JSX.Element {
  const { game, gems, groupIndex } = props;
  const notes = usePlannerNoteEditor(props.noteEdits);
  const handleEditNote = noteHandler(props, notes.edit);
  const [hovered, setHovered] = useState<number>();
  const clearHovered = useCallback(() => {
    setHovered(undefined);
  }, []);
  const highlighted = supportHighlight(gems, props.states, hovered);
  return (
    <>
      <table className="gem-table">
        <thead>
          <tr>
            <td aria-label="Remove" />
            <th scope="col">Gem name:</th>
            <th scope="col">Level:</th>
            <th scope="col">Quality:</th>
            <th scope="col">Enabled:</th>
            <th scope="col">Count:</th>
            {game === "poe2" && <th scope="col">Corrupt:</th>}
            <td aria-label="Error" />
          </tr>
        </thead>
        <tbody>
          {slotIndexes(gems).map((gemIndex) => (
            <GemRow
              key={gemIndex}
              game={game}
              source={props.source}
              gem={gems[gemIndex]}
              groupTitle={props.groupTitle}
              groupIndex={groupIndex}
              gemIndex={gemIndex}
              highlighted={highlighted.has(gemIndex)}
              matchesSocket={props.socketMatches[gemIndex] === true}
              onHover={setHovered}
              onHoverEnd={clearHovered}
              onToggleGem={props.onToggleGem}
              onUpdateGem={props.onUpdateGem}
              onRemoveGem={props.onRemoveGem}
              onEditNote={handleEditNote}
            />
          ))}
        </tbody>
      </table>
      {notes.element}
    </>
  );
}

export { GemList };
