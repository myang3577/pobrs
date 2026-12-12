// The commands of the IPC client that have their own file.

import type { NodePowerCommands, TreeChoiceCommands } from "./tree";
import type { BuildFileCommands } from "./build-files";
import type { CharacterCommands } from "./character";
import type { CompareCommands } from "./compare/compare-tab";
import type { PartyCommands } from "./config";
import type { SkillCommands } from "./gems";
import type { TimelessCommands } from "./timeless";
import type { TreeSpecCommands } from "./tree/specs";

type TopicCommands = BuildFileCommands &
  CharacterCommands &
  CompareCommands &
  NodePowerCommands &
  PartyCommands &
  SkillCommands &
  TimelessCommands &
  TreeChoiceCommands &
  TreeSpecCommands;

export type { TopicCommands };
