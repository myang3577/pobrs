// Ids and levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

/** The smallest build view that the client accepts from the backend. */
const VALID_BUILD_VIEW = {
  active_build_name: null,
  active_config_set: 1,
  active_item_set: 1,
  active_skill_set: 1,
  active_spec: 1,
  all_items: [],
  allocated_nodes: [1],
  allocation_counts: { ascendancy: 0, points: 0, total: 1 },
  ascend_class_name: null,
  bandit: null,
  can_redo: false,
  can_undo: true,
  class_name: "Marauder",
  cluster_graph: { edges: [], nodes: [] },
  config: [],
  config_placeholders: [],
  config_sets: [{ id: 1, title: "Default" }],
  connected_classes: ["Marauder"],
  custom_mod_blocks: [],
  evaluated: true,
  flags: {},
  full_dps_skills: [],
  game: "poe1",
  is_dirty: false,
  item_sets: [{ id: 1, title: "Default" }],
  items: [],
  jewel_items: [{ id: 3, raw: "Rarity: RARE\nBrood Eye\nCobalt Jewel", title: "Brood Eye" }],
  jewel_sockets: [{ item_id: null, item_title: null, node_id: 7, node_name: "Jewel Socket" }],
  level: 90,
  level_auto: false,
  main_socket_group: 1,
  mastery_effects: {},
  node_overrides: [],
  notes: "",
  pantheon_major: null,
  pantheon_minor: null,
  path_attribute: "strength",
  secondary_ascendancy: 0,
  skill_sets: [{ id: 1, title: "Default" }],
  skills: [],
  stats: { Life: 100 },
  strings: {},
  supported_breakdown_stats: ["Life"],
  tree_annotations: {
    anointed_nodes: [],
    class_start_paths: [],
    jewel_radii: [],
    timeless_nodes: [],
  },
  tree_specs: [{ id: 1, title: "Default" }],
  use_second_weapon_set: false,
  visible_config_options: [],
  warnings: [],
};

export { VALID_BUILD_VIEW };
