import type { BuildView, GemView, SkillGroupView } from "../../../backend/types";
import { gemColorClass } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-format";
import { mainSkillGroup } from "../../../shared/skill-choices/main-skill";
import { nonEmpty } from "../preview-types";

const ZERO = 0;
const ONE = 1;
const FIRST = 0;
const SOURCE_PATTERN = /^[^:]+:[^:]+:(?<name>.+)$/u;

interface PreviewGemRow {
  readonly colorClass: string;
  readonly enabled: boolean;
  readonly isSupport: boolean;
  readonly key: string;
  readonly levelQuality: string | undefined;
  readonly name: string;
  readonly skillId: string | undefined;
}

interface PreviewGemGroup {
  readonly enabled: boolean;
  readonly gems: readonly PreviewGemRow[];
  readonly imbuedSupport: string | undefined;
  readonly index: number;
  readonly isMain: boolean;
  readonly slotBadge: string | undefined;
  readonly source: string | undefined;
  readonly title: string;
}

function formatLevelQuality(level: number | null, quality: number | null): string | undefined {
  if (level !== null && quality !== null) {
    return `${level}/${quality}`;
  }
  if (level !== null) {
    return `${level}`;
  }
  if (quality !== null) {
    return `${quality}%`;
  }
  return undefined;
}

function gemPrefix(isSupport: boolean): string {
  if (isSupport) {
    return "support";
  }
  return "active";
}

interface IndexedGem {
  readonly gem: GemView;
  readonly originalIndex: number;
}

function activeSkillNameForGem(group: SkillGroupView, gemIndex: number): string | undefined {
  for (const [skillIndex, ownerIndex] of group.active_skill_gems.entries()) {
    if (ownerIndex === gemIndex) {
      const name = nonEmpty(group.active_skills[skillIndex]);
      if (name !== undefined) {
        return name;
      }
    }
  }
  return undefined;
}

function resolveGemName(group: SkillGroupView, gem: GemView, originalIndex: number): string {
  return (
    nonEmpty(gem.name_spec) ??
    activeSkillNameForGem(group, originalIndex) ??
    nonEmpty(gem.skill_id) ??
    nonEmpty(group.label) ??
    "Skill"
  );
}

function toPreviewGemRow(gem: GemView, name: string, key: string): PreviewGemRow {
  return {
    colorClass: gemColorClass(gem.color),
    enabled: gem.enabled,
    isSupport: gem.is_support,
    key,
    levelQuality: formatLevelQuality(gem.level, gem.quality),
    name,
    skillId: gem.skill_id ?? undefined,
  };
}

function orderGroupGems(group: SkillGroupView): readonly PreviewGemRow[] {
  const indexed: readonly IndexedGem[] = group.gems.map((gem, originalIndex) => ({
    gem,
    originalIndex,
  }));
  const ordered = [
    ...indexed.filter((entry) => !entry.gem.is_support),
    ...indexed.filter((entry) => entry.gem.is_support),
  ];
  const seen = new Map<string, number>();
  return ordered.map(({ gem, originalIndex }) => {
    const name = resolveGemName(group, gem, originalIndex);
    const base = `${gemPrefix(gem.is_support)}:${name}`;
    const count = seen.get(base) ?? ZERO;
    seen.set(base, count + ONE);
    return toPreviewGemRow(gem, name, `${base}:${count}`);
  });
}

function resolveGroupSource(group: SkillGroupView): string | undefined {
  const granted = nonEmpty(group.granted_by?.name);
  if (granted !== undefined) {
    return granted;
  }
  const rawSource = nonEmpty(group.source);
  if (rawSource === undefined) {
    return undefined;
  }
  const matched = SOURCE_PATTERN.exec(rawSource)?.groups?.["name"];
  return nonEmpty(matched) ?? rawSource;
}

function fallbackGroupTitle(group: SkillGroupView): string {
  const firstGem = group.gems[FIRST];
  if (firstGem !== undefined) {
    const resolved =
      nonEmpty(firstGem.name_spec) ??
      activeSkillNameForGem(group, FIRST) ??
      nonEmpty(firstGem.skill_id);
    if (resolved !== undefined) {
      return resolved;
    }
  }
  return nonEmpty(group.active_skills[FIRST]) ?? "Skill group";
}

function resolveGroupTitle(group: SkillGroupView): {
  readonly slotBadge: string | undefined;
  readonly title: string;
} {
  const label = nonEmpty(group.label);
  const slot = nonEmpty(group.slot);
  if (label !== undefined) {
    if (slot !== undefined && slot !== label) {
      return { slotBadge: slot, title: label };
    }
    return { slotBadge: undefined, title: label };
  }
  if (slot !== undefined) {
    return { slotBadge: undefined, title: slot };
  }
  return {
    slotBadge: undefined,
    title: fallbackGroupTitle(group),
  };
}

/** Socket groups of the active skill set in build order, with active gems before supports. */
function buildPreviewGemGroups(build: BuildView): readonly PreviewGemGroup[] {
  const mainIndex = mainSkillGroup(build)?.groupIndex;
  return build.skills.map((group, index) => {
    const { slotBadge, title } = resolveGroupTitle(group);
    return {
      enabled: group.enabled,
      gems: orderGroupGems(group),
      imbuedSupport: nonEmpty(group.imbued_support),
      index,
      isMain: index === mainIndex,
      slotBadge,
      source: resolveGroupSource(group),
      title,
    };
  });
}

export { buildPreviewGemGroups };
export type { PreviewGemGroup, PreviewGemRow };
