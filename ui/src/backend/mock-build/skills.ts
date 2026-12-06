// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type { BuildView, IpcClient } from "../types";
import {
  addGem,
  addSkillGroup,
  removeGem,
  removeSkillGroup,
  setGemSkillPart,
  setImbuedSupport,
  setMainSocketGroup,
  setSkillGroupFullDps,
  toggleGem,
  toggleGroup,
  updateGem,
  updateSkillGroup,
} from "../mock-edits";

type SkillMockCommands = Pick<
  IpcClient,
  | "addGem"
  | "addSkillGroup"
  | "removeGem"
  | "removeSkillGroup"
  | "setGemSkillPart"
  | "setImbuedSupport"
  | "setMainSocketGroup"
  | "setSkillGroupFullDps"
  | "toggleGem"
  | "toggleSkillGroup"
  | "updateGem"
  | "updateSkillGroup"
>;

/** The skill group and gem commands of the mock backend. `edit` applies and records an edit. */
function createSkillMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
): SkillMockCommands {
  return {
    addGem: async (input) => edit((build) => addGem(build, input)),
    addSkillGroup: async (label, slot) => edit((build) => addSkillGroup(build, label, slot)),
    removeGem: async (groupIndex, gemIndex) =>
      edit((build) => removeGem(build, groupIndex, gemIndex)),
    removeSkillGroup: async (groupIndex) => edit((build) => removeSkillGroup(build, groupIndex)),
    setGemSkillPart: async (groupIndex, gemIndex, skillPart) =>
      edit((build) => setGemSkillPart(build, [groupIndex, gemIndex], skillPart)),
    setImbuedSupport: async (groupIndex, imbuedSupport) =>
      edit((build) => setImbuedSupport(build, groupIndex, imbuedSupport)),
    setMainSocketGroup: async (mainSocketGroup) =>
      edit((build) => setMainSocketGroup(build, mainSocketGroup)),
    setSkillGroupFullDps: async (groupIndex, includeInFullDps) =>
      edit((build) => setSkillGroupFullDps(build, groupIndex, includeInFullDps)),
    toggleGem: async (groupIndex, gemIndex) =>
      edit((build) => toggleGem(build, groupIndex, gemIndex)),
    toggleSkillGroup: async (groupIndex) => edit((build) => toggleGroup(build, groupIndex)),
    updateGem: async (input) => edit((build) => updateGem(build, input)),
    updateSkillGroup: async (input) => edit((build) => updateSkillGroup(build, input)),
  };
}

export { createSkillMockCommands };
