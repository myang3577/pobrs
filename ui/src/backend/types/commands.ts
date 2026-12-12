// The commands of the IPC client that have their own file.

import type { NodePowerCommands, TreeChoiceCommands } from "./tree";
import type { BuildFileCommands } from "./build-files";
import type { CharacterCommands } from "./character";
import type { SkillCommands } from "./gems";
import type { TimelessCommands } from "./timeless";

type TopicCommands = BuildFileCommands &
  CharacterCommands &
  NodePowerCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands;

export type { TopicCommands };
