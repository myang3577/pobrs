// The commands of the IPC client that are grouped by topic, and the item line commands.

import type { AffixCommands } from "./affixes";
import type { BuildFileCommands } from "./build-files";
import type { BuildView } from "./index";
import type { CharacterCommands } from "./character";
import type { SkillCommands } from "./gems";
import type { TimelessCommands } from "./timeless";
import type { TreeChoiceCommands } from "./tree";
import type { TreeSpecCommands } from "./tree/specs";

/** A modifier line of an item card, for `toggleItemModLine`. */
interface CardLineRef {
  /** Text with the rolled values. */
  readonly text: string;
  /** Text with the ranges of the values. */
  readonly range_text: string;
  /** Number of earlier lines of the card with the same text. */
  readonly occurrence: number;
}

interface ItemListCommands {
  /** Moves an item before item `beforeId`, or to the end, in the item list that the file saves. */
  moveItem: (itemId: number, beforeId: number | null) => Promise<BuildView>;
}

interface ItemLineCommands {
  /** Item text with the anoints, enchantments, implicits, and runes that it takes when pasted. */
  migratedItemText: (rawText: string) => Promise<string>;
  /** Turns a modifier line of a build item off, or on when it is off. */
  toggleItemModLine: (itemId: number, line: CardLineRef) => Promise<BuildView>;
}

type TopicCommands = AffixCommands &
  BuildFileCommands &
  CharacterCommands &
  ItemLineCommands &
  ItemListCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands &
  TreeSpecCommands;

export type { CardLineRef, TopicCommands };
