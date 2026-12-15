// Gems and skill groups for tests.

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { GemView, SkillGroupView } from "../../backend/types";

/** An enabled active gem at level 20. */
function plainGem(nameSpec: string): GemView {
  return {
    corruption: null,
    count: 1,
    enabled: true,
    err_msg: null,
    is_granted: false,
    is_support: false,
    level: 20,
    name_spec: nameSpec,
    quality: 0,
    vaal_skills: [],
  };
}

/** An enabled group of the user, without a slot, that holds `gems`. */
function plainGroup(label: string, gems: readonly GemView[]): SkillGroupView {
  return {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    display_label: label || "<No active skills>",
    enabled: true,
    gems,
    granted_by: null,
    group_count: null,
    imbued_support: null,
    include_in_full_dps: false,
    item_sockets: null,
    label,
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    optimise_sockets: "hidden",
    slot: null,
    socket_matches: [],
    source: null,
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets: null,
  };
}

export { plainGem, plainGroup };
