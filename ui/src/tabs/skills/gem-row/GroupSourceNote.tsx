import type { Game, GroupGemStates, SkillGroupView } from "../../../backend/types";
import type { JSX } from "react";

interface GroupSourceNoteProps {
  readonly game: Game;
  readonly group: SkillGroupView;
  /** The gem states of the group, for its explosion sources and `noSupports`. */
  readonly states: GroupGemStates | undefined;
}

const EXPLODE_SOURCE = "Explode";
const CONFIG_SOURCE = "Config";
const UNKNOWN_SOURCE = "?";

function explodeNote(sources: readonly string[]): string {
  return [
    "This is a special group created for the enemy explosion effect,",
    "which comes from the following sources:",
    ...sources.map((source) => `\t${source}`),
    "You cannot delete this group, but it will disappear if you lose the above sources.",
  ].join("\n");
}

/** The name of the item or the passive that grants the group, as the note quotes it. */
function sourceName(group: SkillGroupView, fromNode: boolean): string {
  const fromItem = group.source?.startsWith("Item:") === true;
  if (fromItem || fromNode) {
    return `'${group.granted_by?.name ?? UNKNOWN_SOURCE}'`;
  }
  return `'${UNKNOWN_SOURCE}'`;
}

/** What the user must do to lose the group. */
function lossOf(fromNode: boolean): string {
  if (fromNode) {
    return "un-allocate the node.";
  }
  return "un-equip the item.";
}

/** The note of a group that an item or a passive grants (`PoE` 1 `sourceNote.label`). */
function grantedNote(group: SkillGroupView, noSupports: boolean): string {
  const fromNode = group.source?.startsWith("Tree:") === true;
  const source = sourceName(group, fromNode);
  const [activeGem] = group.gems;
  const skill = activeGem?.name_spec ?? "";
  const loss = lossOf(fromNode);
  const lines = [
    `This is a special group created for the '${skill}' skill,`,
    `which is being provided by ${source}.`,
    `You cannot delete this group, but it will disappear if you ${loss}`,
  ];
  if (!noSupports && !fromNode) {
    lines.push(
      "",
      "You cannot add support gems to this group, but support gems in",
      `any other group socketed into ${source}`,
      "will automatically apply to the skill.",
    );
  }
  return lines.join("\n");
}

/** The note text, or `undefined` for a group without one. */
function noteText(props: GroupSourceNoteProps): string | undefined {
  const { game, group, states } = props;
  if (group.source === null || group.source === CONFIG_SOURCE) {
    return undefined;
  }
  if (group.source === EXPLODE_SOURCE) {
    return explodeNote(states?.explode_sources ?? []);
  }
  if (game === "poe2") {
    return undefined;
  }
  return grantedNote(group, states?.no_supports === true);
}

/**
 * The note below the settings of a generated group: in `PoE` 1 the skill that an item or a passive
 * grants and how supports apply to it, in both games the sources of the enemy explosion group.
 */
function GroupSourceNote(props: GroupSourceNoteProps): JSX.Element | undefined {
  const text = noteText(props);
  if (text === undefined) {
    return undefined;
  }
  return <p className="group-source-note">{text}</p>;
}

export { GroupSourceNote };
