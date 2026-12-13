import type { BuildView, GemView, SkillGroupView } from "../../../backend/types";
import { gemColorClass } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-format";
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

function toPreviewGemRow(gem: GemView, key: string): PreviewGemRow {
  return {
    colorClass: gemColorClass(gem.color),
    enabled: gem.enabled,
    isSupport: gem.is_support,
    key,
    levelQuality: formatLevelQuality(gem.level, gem.quality),
    name: gem.name_spec,
    skillId: gem.skill_id ?? undefined,
  };
}

function orderGroupGems(gems: readonly GemView[]): readonly PreviewGemRow[] {
  const ordered = [
    ...gems.filter((gem) => !gem.is_support),
    ...gems.filter((gem) => gem.is_support),
  ];
  const seen = new Map<string, number>();
  return ordered.map((gem) => {
    const base = `${gemPrefix(gem.is_support)}:${gem.name_spec}`;
    const count = seen.get(base) ?? ZERO;
    seen.set(base, count + ONE);
    return toPreviewGemRow(gem, `${base}:${count}`);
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
    title: nonEmpty(group.gems[FIRST]?.name_spec) ?? "Skill group",
  };
}

/** Socket groups of the active skill set in build order, with active gems before supports. */
function buildPreviewGemGroups(build: BuildView): readonly PreviewGemGroup[] {
  return build.skills.map((group, index) => {
    const { slotBadge, title } = resolveGroupTitle(group);
    return {
      enabled: group.enabled,
      gems: orderGroupGems(group.gems),
      imbuedSupport: nonEmpty(group.imbued_support),
      index,
      isMain: build.main_socket_group === index + ONE,
      slotBadge,
      source: resolveGroupSource(group),
      title,
    };
  });
}

export { buildPreviewGemGroups };
export type { PreviewGemGroup, PreviewGemRow };
