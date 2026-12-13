import type { BuildView, SkillGroupView } from "../../backend/types";
import { GAME_LABELS } from "../../shared/game-labels";
import type { PreviewHeaderData } from "./preview-types";
import { nonEmpty } from "./preview-types";

const ZERO = 0;
const ONE = 1;
const FIRST = 0;

function formatTreeVersion(version: string | null | undefined): string | undefined {
  const clean = nonEmpty(version);
  if (clean === undefined) {
    return undefined;
  }
  return clean.replaceAll("_", ".");
}

function clampIndex(oneBased: number, length: number): number {
  return Math.min(Math.max(oneBased, ONE), length) - ONE;
}

function activeSkillOfGroup(group: SkillGroupView): string | undefined {
  if (group.active_skills.length > ZERO) {
    const index = clampIndex(group.main_active_skill, group.active_skills.length);
    const active = nonEmpty(group.active_skills[index] ?? group.active_skills[FIRST]);
    if (active !== undefined) {
      return active;
    }
  }
  const gem = group.gems.find((entry) => entry.enabled) ?? group.gems[FIRST];
  return nonEmpty(gem?.name_spec);
}

/** Main active skill name of the active socket group, or `MainSkillName` string fallback. */
function resolveMainSkill(build: BuildView): string | undefined {
  if (build.skills.length > ZERO) {
    const group = build.skills[clampIndex(build.main_socket_group, build.skills.length)];
    const skill = group && activeSkillOfGroup(group);
    if (skill !== undefined) {
      return skill;
    }
  }
  return nonEmpty(build.strings["MainSkillName"]);
}

/** Header metadata derived from `build` and an optional fallback `targetVersion`. */
function buildPreviewHeader(build: BuildView, targetVersion?: string | null): PreviewHeaderData {
  const role = nonEmpty(build.ascend_class_name) ?? nonEmpty(build.class_name);
  const mainSkill = resolveMainSkill(build);
  const titleParts = [`Level ${build.level}`, role, mainSkill].filter(
    (part): part is string => part !== undefined,
  );
  return {
    ascendClassName: build.ascend_class_name,
    className: build.class_name,
    gameLabel: GAME_LABELS[build.game],
    mainSkill,
    title: titleParts.join(" "),
    treeVersion: formatTreeVersion(build.tree_version) ?? formatTreeVersion(targetVersion),
  };
}

export { buildPreviewHeader };
