import { clampOneBased, mainSkillGroup } from "../../shared/skill-choices/main-skill";
import type { BuildView } from "../../backend/types";
import { GAME_LABELS } from "../../shared/game-labels";
import type { PreviewHeaderData } from "./preview-types";
import { nonEmpty } from "./preview-types";

const FIRST_POSITION = 1;
const EMPTY_ASCENDANCIES = new Set(["", "none", "unascended"]);

/** The ascendancy name, or `undefined` for an unascended build. */
function normalizeAscendancyName(name: string | null | undefined): string | undefined {
  const trimmed = name?.trim() ?? "";
  if (EMPTY_ASCENDANCIES.has(trimmed.toLowerCase())) {
    return undefined;
  }
  return trimmed;
}

function formatTreeVersion(version: string | null | undefined): string | undefined {
  const clean = nonEmpty(version);
  if (clean === undefined) {
    return undefined;
  }
  return clean.replaceAll("_", ".");
}

function resolveMainSkill(build: BuildView): string | undefined {
  const main = mainSkillGroup(build);
  if (main === undefined) {
    return undefined;
  }
  const active = clampOneBased(main.group.main_active_skill, main.group.active_skills.length);
  if (active === undefined) {
    return undefined;
  }
  return nonEmpty(main.group.active_skills[active - FIRST_POSITION]);
}

/** Header metadata derived from `build` and an optional fallback `targetVersion`. */
function buildPreviewHeader(build: BuildView, targetVersion?: string | null): PreviewHeaderData {
  const ascendancy = normalizeAscendancyName(build.ascend_class_name);
  const role = ascendancy ?? nonEmpty(build.class_name);
  const mainSkill = resolveMainSkill(build);
  const titleParts = [`Level ${build.level}`, role, mainSkill].filter(
    (part): part is string => part !== undefined,
  );
  return {
    gameLabel: GAME_LABELS[build.game],
    mainSkill,
    title: titleParts.join(" "),
    treeVersion: formatTreeVersion(build.tree_version) ?? formatTreeVersion(targetVersion),
  };
}

export { buildPreviewHeader };
