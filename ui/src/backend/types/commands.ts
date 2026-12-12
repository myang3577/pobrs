// The commands of the IPC client that have their own file.

import type { BuildFileCommands, ViewStateCommands } from "./build-files";
import type { NodePowerCommands, TreeChoiceCommands } from "./tree";
import type { CharacterCommands } from "./character";
import type { PartyCommands } from "./config";
import type { SkillCommands } from "./gems";
import type { TimelessCommands } from "./timeless";
import type { TreeSpecCommands } from "./tree/specs";

type TopicCommands = BuildFileCommands &
  CharacterCommands &
  NodePowerCommands &
  PartyCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands &
  TreeSpecCommands &
  ViewStateCommands;

export type { TopicCommands };
