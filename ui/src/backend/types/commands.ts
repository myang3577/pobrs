// The commands of the IPC client that have their own file.

import type { BuildFileCommands } from "./build-files";
import type { CharacterCommands } from "./character";
import type { CompareCommands } from "./compare/compare-tab";
import type { SkillCommands } from "./gems";
import type { TimelessCommands } from "./timeless";
import type { TreeChoiceCommands } from "./tree";
import type { TreeSpecCommands } from "./tree/specs";

type TopicCommands = BuildFileCommands &
  CharacterCommands &
  CompareCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands &
  TreeSpecCommands;

export type { TopicCommands };
