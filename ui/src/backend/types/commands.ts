// The commands of the IPC client that have their own file.

import type { BuildFileCommands } from "./build-files";
import type { CharacterCommands } from "./character";
import type { PartyCommands } from "./config";
import type { SkillCommands } from "./gems";
import type { TimelessCommands } from "./timeless";
import type { TreeChoiceCommands } from "./tree";

type TopicCommands = BuildFileCommands &
  CharacterCommands &
  PartyCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands;

export type { TopicCommands };
