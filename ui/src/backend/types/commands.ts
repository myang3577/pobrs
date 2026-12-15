// The commands of the IPC client that are grouped by topic, and the item line commands.

import type { BuildFileCommands, ViewStateCommands } from "./build-files";
import type { BuildView, ItemModDialogCommands } from "./index";
import type { GemSelectionCommands, SkillCommands } from "./gems";
import type { NodePowerCommands, TreeChoiceCommands } from "./tree";
import type { AffixCommands } from "./affixes";
import type { CharacterCommands } from "./character";
import type { CompareCommands } from "./compare/compare-tab";
import type { PartyCommands } from "./config";
import type { TimelessCommands } from "./timeless";
import type { TreeSpecCommands } from "./tree/specs";

interface ItemListCommands {
  /** Moves an item before item `beforeId`, or to the end, in the item list that the file saves. */
  moveItem: (itemId: number, beforeId: number | null) => Promise<BuildView>;
}

interface ItemLineCommands {
  /** Item text with the anoints, enchantments, implicits, and runes that it takes when pasted. */
  migratedItemText: (rawText: string) => Promise<string>;
  /**
   * Turns a modifier line of a build item off, or on when it is off. `line` is the index of the
   * line in the item text, from `source` of the card line.
   */
  toggleItemModLine: (itemId: number, line: number) => Promise<BuildView>;
}

type TopicCommands = AffixCommands &
  BuildFileCommands &
  CharacterCommands &
  CompareCommands &
  GemSelectionCommands &
  ItemLineCommands &
  ItemListCommands &
  ItemModDialogCommands &
  NodePowerCommands &
  PartyCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands &
  TreeSpecCommands &
  ViewStateCommands;

export type { TopicCommands };
