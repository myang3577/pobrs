// A skill card and the list of the cards are one unit.
/* oxlint-disable react/no-multi-comp */

import { GemTooltipCard } from "../../../assets/ui-art/gem-tooltip/GemTooltipCard";
import type { JSX } from "react";
import type { NodeGrantedSkill } from "../../../backend/types/tree";
import { useAssetManifest } from "../../../assets/ui-art/resolvers/asset-context-state";
import { useGemTooltip } from "../../../assets/ui-art/gem-tooltip/gem-tooltip-loader";

const NONE = 0;

/** The tooltip of one skill that the node grants, at the level of its mod. */
function GrantedSkillCard({ skill }: { readonly skill: NodeGrantedSkill }): JSX.Element {
  const { game } = useAssetManifest();
  const state = useGemTooltip(game, {
    level: skill.level,
    nameSpec: skill.skill_id,
    quality: 0,
    skillId: skill.skill_id,
  });
  return <GemTooltipCard nameSpec={skill.skill_id} state={state} />;
}

/**
 * The tooltips of the skills that the node grants, in a box next to the node tooltip like the
 * skill tooltip of upstream `PassiveTreeView:AddNodeTooltip`.
 */
function GrantedSkills({
  skills,
}: {
  readonly skills: readonly NodeGrantedSkill[];
}): JSX.Element | undefined {
  if (skills.length === NONE) {
    return undefined;
  }
  return (
    <div className="tree-tooltip tree-tooltip-skills" aria-label="Granted skills">
      {skills.map((skill) => (
        <GrantedSkillCard key={`${skill.skill_id}:${skill.level}`} skill={skill} />
      ))}
    </div>
  );
}

export { GrantedSkills };
