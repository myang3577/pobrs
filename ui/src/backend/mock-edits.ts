// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/no-ternary */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, ConfigValue, ExportedBuild, SkillGroupView } from "./types";

const DEMO_ALLOCATED_COUNT = 4;
const LIFE_PER_NODE = 10;

/** Recalculates the demo stats. Each node beyond the demo allocation adds life. */
function recalculate(build: BuildView, baseLife: number): BuildView {
  if (!build.evaluated) {
    return build;
  }
  const extraNodes = build.allocated_nodes.length - DEMO_ALLOCATED_COUNT;
  return { ...build, stats: { ...build.stats, Life: baseLife + extraNodes * LIFE_PER_NODE } };
}

function toggleNode(build: BuildView, nodeId: number): BuildView {
  const allocated = build.allocated_nodes.includes(nodeId)
    ? build.allocated_nodes.filter((id) => id !== nodeId)
    : [...build.allocated_nodes, nodeId];
  return { ...build, allocated_nodes: allocated };
}

function updateGroup(
  build: BuildView,
  groupIndex: number,
  update: (group: SkillGroupView) => SkillGroupView,
): BuildView {
  if (build.skills[groupIndex] === undefined) {
    throw new Error(`skill group ${groupIndex} not found in the active build`);
  }
  const skills = build.skills.map((group, index) => (index === groupIndex ? update(group) : group));
  return { ...build, skills };
}

function toggleGroup(build: BuildView, groupIndex: number): BuildView {
  return updateGroup(build, groupIndex, (group) => ({ ...group, enabled: !group.enabled }));
}

function toggleGem(build: BuildView, groupIndex: number, gemIndex: number): BuildView {
  return updateGroup(build, groupIndex, (group) => {
    if (group.gems[gemIndex] === undefined) {
      throw new Error(`gem ${gemIndex} not found in the skill group`);
    }
    const gems = group.gems.map((gem, index) =>
      index === gemIndex ? { ...gem, enabled: !gem.enabled } : gem,
    );
    return { ...group, gems };
  });
}

function setConfig(build: BuildView, name: string, value: ConfigValue): BuildView {
  if (value.type === "number" && !Number.isFinite(value.value)) {
    throw new Error(`config value '${name}' must be a finite number`);
  }
  const entry = { kind: value.type, name, value: String(value.value) };
  const known = build.config.some((input) => input.name === name);
  const config = known
    ? build.config.map((input) => (input.name === name ? entry : input))
    : [...build.config, entry];
  return { ...build, config };
}

function escapeXml(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

/** A small stand-in for the XML and share code that the backend writes. */
function exportOf(build: BuildView): ExportedBuild {
  const root = build.game === "poe2" ? "PathOfBuilding2" : "PathOfBuilding";
  const nodes = build.allocated_nodes.join(",");
  const xml =
    `<${root}><Build level="${build.level}"/>` +
    `<Tree activeSpec="1"><Spec nodes="${nodes}"/></Tree>` +
    `<Notes>${escapeXml(build.notes)}</Notes></${root}>`;
  const share_code = btoa(xml).replaceAll("+", "-").replaceAll("/", "_");
  return { share_code, xml };
}

export { exportOf, recalculate, setConfig, toggleGem, toggleGroup, toggleNode };
