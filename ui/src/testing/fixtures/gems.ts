// Gems for tests.

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { GemView } from "../../backend/types";
import type { GroupGemStates } from "../../backend/types/gems";

/** An enabled active gem at level 20. */
function plainGem(nameSpec: string): GemView {
  return {
    corruption: null,
    count: 1,
    enabled: true,
    is_granted: false,
    is_support: false,
    level: 20,
    name_spec: nameSpec,
    part_count: 0,
    quality: 0,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
    vaal_skills: [],
  };
}

/** Loads no gem states, for a group tooltip that a test does not show. */
async function noGemStates(): Promise<GroupGemStates> {
  await Promise.resolve();
  return { active_skills: [], gems: [] };
}

export { noGemStates, plainGem };
