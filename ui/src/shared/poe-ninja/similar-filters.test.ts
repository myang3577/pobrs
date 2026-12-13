// Node and item ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, GemView, SkillGroupView } from "../../backend/types";
import { blankBuild, demoBuild, demoTree } from "../../backend/mock-demo";
import {
  defaultSimilarSelection,
  similarBuildFilters,
  similarBuildsSearch,
} from "./similar-filters";
import { describe, expect, it } from "vitest";
import type { SimilarBuildFilters } from "./similar-filters";
import { plainGem } from "../../testing/fixtures/gems";
import { treeNodeView } from "../../testing/fixtures/tree-node";

const TREE = demoTree("poe1");

function supportGem(nameSpec: string): GemView {
  return { ...plainGem(nameSpec), is_support: true };
}

/** A group of `gems`. `fields` sets the other values. */
function skillGroup(
  gems: readonly GemView[],
  fields: Partial<SkillGroupView> = {},
): SkillGroupView {
  const [template] = demoBuild("poe1", true).skills;
  if (template === undefined) {
    throw new Error("the demo build has no skill group");
  }
  const activeGems = [...gems.keys()].filter((index) => {
    const gem = gems[index];
    return gem !== undefined && gem.enabled && !gem.is_support;
  });
  return {
    ...template,
    active_skill_gems: activeGems,
    active_skills: activeGems.map((index) => gems[index]?.name_spec ?? ""),
    gems,
    main_active_skill: 1,
    ...fields,
  };
}

function buildWith(fields: Partial<BuildView>): BuildView {
  return { ...demoBuild("poe1", true), ...fields };
}

function equipped(id: number, slot: string, raw: string): BuildView["items"][number] {
  const [template] = demoBuild("poe1", true).items;
  if (template === undefined) {
    throw new Error("the demo build has no item");
  }
  return { ...template, id, raw, slot };
}

describe(similarBuildFilters, () => {
  it("reads the class, main skill, and nothing else from the demo build", () => {
    expect(similarBuildFilters(demoBuild("poe1", true), TREE)).toStrictEqual({
      classes: ["Juggernaut"],
      keystones: [],
      mainSkill: "Cleave",
      skills: [],
      supports: [],
      uniques: [],
    });
  });

  it("uses the class when the build has no ascendancy", () => {
    expect(similarBuildFilters(blankBuild("poe1", true), TREE).classes).toStrictEqual(["Marauder"]);
    expect(
      similarBuildFilters(buildWith({ ascend_class_name: "None" }), TREE).classes,
    ).toStrictEqual(["Marauder"]);
  });

  it("takes the chosen main active skill of the main socket group", () => {
    const build = buildWith({
      main_socket_group: 2,
      skills: [
        skillGroup([plainGem("Herald of Ash")]),
        skillGroup([plainGem("Flame Dash"), plainGem("Cyclone")], { main_active_skill: 2 }),
      ],
    });
    expect(similarBuildFilters(build, TREE).mainSkill).toBe("Cyclone");
  });

  it("has no main skill when the main socket group has no active skill", () => {
    const build = buildWith({ skills: [skillGroup([supportGem("Brutality")])] });
    expect(similarBuildFilters(build, TREE).mainSkill).toBeUndefined();
  });

  it("clamps out-of-range main_socket_group and main_active_skill", () => {
    const groups = [
      skillGroup([plainGem("Herald of Ash")]),
      skillGroup([plainGem("Flame Dash"), plainGem("Cyclone")], { main_active_skill: 5 }),
    ];
    const highGroup = buildWith({ main_socket_group: 6, skills: groups });
    const lowGroup = buildWith({ main_socket_group: 0, skills: groups });
    const lowActiveGroup = skillGroup([plainGem("Flame Dash"), plainGem("Cyclone")], {
      main_active_skill: 0,
    });
    const lowActive = buildWith({ main_socket_group: 1, skills: [lowActiveGroup] });
    const empty = buildWith({ main_socket_group: 1, skills: [] });
    expect(similarBuildFilters(highGroup, TREE).mainSkill).toBe("Cyclone");
    expect(similarBuildFilters(lowGroup, TREE).mainSkill).toBe("Herald of Ash");
    expect(similarBuildFilters(lowActive, TREE).mainSkill).toBe("Flame Dash");
    expect(similarBuildFilters(empty, TREE).mainSkill).toBeUndefined();
  });

  it("skips gems with blank name_spec", () => {
    const group = skillGroup([plainGem("Cyclone"), plainGem(""), plainGem("   "), supportGem("")]);
    const filters = similarBuildFilters(buildWith({ main_socket_group: 1, skills: [group] }), TREE);
    expect(filters.mainSkill).toBe("Cyclone");
    expect(filters.skills).toStrictEqual([]);
    expect(filters.supports).toStrictEqual([]);

    const mainBlank = buildWith({ skills: [skillGroup([plainGem("  ")])] });
    expect(similarBuildFilters(mainBlank, TREE).mainSkill).toBeUndefined();
  });

  it("skips synthetic explosion groups", () => {
    const poe1Explode = skillGroup([{ ...plainGem(""), is_granted: true }, supportGem("   ")], {
      label: "On Kill Monster Explosion",
      source: "Explode",
    });
    const poe2Explode = skillGroup(
      [
        { ...plainGem("On Kill Monster Explosion"), is_granted: true },
        supportGem("Concentrated Effect"),
      ],
      { source: "Explode" },
    );
    const cyclone = skillGroup([plainGem("Cyclone")]);
    const filters = similarBuildFilters(
      buildWith({ main_socket_group: 1, skills: [cyclone, poe1Explode, poe2Explode] }),
      TREE,
    );
    expect(filters.skills).toStrictEqual([]);
    expect(filters.supports).toStrictEqual([]);

    const mainExplode = buildWith({ main_socket_group: 2, skills: [cyclone, poe2Explode] });
    expect(similarBuildFilters(mainExplode, TREE).mainSkill).toBeUndefined();
  });

  it("lists the other enabled skills and supports of enabled groups once, in build order", () => {
    const granted: GemView = { ...plainGem("Herald of Thunder"), is_granted: true };
    const build = buildWith({
      skills: [
        skillGroup([plainGem("Cyclone"), supportGem("Brutality"), supportGem("Melee Splash")]),
        skillGroup([plainGem("Blood Rage"), plainGem("Cyclone"), supportGem("Brutality")]),
        skillGroup([granted, { ...plainGem("Vitality"), enabled: false }]),
        skillGroup([plainGem("Leap Slam"), supportGem("Faster Attacks")], { enabled: false }),
        skillGroup([{ ...supportGem("Fortify"), enabled: false }]),
      ],
    });
    const filters = similarBuildFilters(build, TREE);
    expect(filters.skills).toStrictEqual(["Blood Rage", "Herald of Thunder"]);
    expect(filters.supports).toStrictEqual(["Brutality Support", "Melee Splash Support"]);
  });

  it("keeps the PoE 2 support gem names", () => {
    const build = {
      ...demoBuild("poe2", true),
      skills: [skillGroup([plainGem("Spark"), supportGem("Brutality")])],
    };
    expect(similarBuildFilters(build, demoTree("poe2")).supports).toStrictEqual(["Brutality"]);
  });
});

describe("similarBuildFilters keystones and uniques", () => {
  it("lists the allocated keystones of the tree", () => {
    const tree = {
      ...TREE,
      nodes: [
        ...TREE.nodes,
        treeNodeView({ id: 20, kind: "keystone", name: "Resolute Technique" }),
        treeNodeView({ id: 21, kind: "keystone", name: "Elemental Overload" }),
        treeNodeView({ id: 22, kind: "notable", name: "Heart of Oak" }),
      ],
    };
    const build = buildWith({ allocated_nodes: [1, 6, 21, 22] });
    expect(similarBuildFilters(build, tree).keystones).toStrictEqual([
      "keystone 6",
      "Elemental Overload",
    ]);
  });

  it("uses Timeless Jewel keystone names and includes allocated cluster keystones", () => {
    const base = demoBuild("poe1", true);
    const tree = {
      ...TREE,
      nodes: [
        ...TREE.nodes,
        treeNodeView({ id: 30, kind: "keystone", name: "Pain Attunement" }),
        treeNodeView({ id: 31, kind: "keystone", name: "Zealot's Oath" }),
      ],
    };
    const build = buildWith({
      allocated_nodes: [30, 31, 65_536, 65_538],
      cluster_graph: {
        edges: [],
        nodes: [
          treeNodeView({ id: 65_536, kind: "keystone", name: "Hollow Palm Technique" }),
          treeNodeView({ id: 65_537, kind: "keystone", name: "Lone Messenger" }),
          treeNodeView({ id: 65_538, kind: "notable", name: "Fettle" }),
        ],
      },
      tree_annotations: {
        ...base.tree_annotations,
        timeless_nodes: [
          {
            display_name: "Divine Flesh",
            jewel_name: "Glorious Vanity",
            node_id: 30,
            original_name: "Pain Attunement",
            replaced: true,
            stats: ["50% of Elemental Damage taken as Chaos Damage"],
          },
        ],
      },
    });
    expect(similarBuildFilters(build, tree).keystones).toStrictEqual([
      "Divine Flesh",
      "Zealot's Oath",
      "Hollow Palm Technique",
    ]);
  });

  it("lists the equipped uniques once and the socketed unique jewels", () => {
    const build = buildWith({
      items: [
        equipped(1, "Ring 1", "Rarity: UNIQUE\nVentor's Gamble\nGold Ring"),
        equipped(2, "Ring 2", "Rarity: UNIQUE\nVentor's Gamble\nGold Ring"),
        equipped(4, "Body Armour", "Rarity: RARE\nDoom Shell\nAstral Plate"),
        equipped(5, "Flask 1", "Rarity: UNIQUE\nBottled Faith\nSulphur Flask"),
      ],
      jewel_items: [
        { id: 7, raw: "Rarity: UNIQUE\nWatcher's Eye\nPrismatic Jewel", title: "Watcher's Eye" },
        { id: 8, raw: "Rarity: UNIQUE\nForbidden Flame\nCrimson Jewel", title: "Forbidden Flame" },
      ],
      jewel_sockets: [{ item_id: 7, item_title: "Watcher's Eye", node_id: 8, node_name: "Jewel" }],
    });
    expect(similarBuildFilters(build, TREE).uniques).toStrictEqual([
      "Ventor's Gamble",
      "Bottled Faith",
      "Watcher's Eye",
    ]);
  });
});

const FILTERS: SimilarBuildFilters = {
  classes: ["Juggernaut"],
  keystones: ["Resolute Technique"],
  mainSkill: "Cyclone",
  skills: ["Blood Rage"],
  supports: ["Brutality Support"],
  uniques: ["Ventor's Gamble"],
};

describe(defaultSimilarSelection, () => {
  it("selects only the class and the main skill", () => {
    expect(defaultSimilarSelection(FILTERS)).toStrictEqual({
      classes: ["Juggernaut"],
      keystones: [],
      mainSkill: "Cyclone",
      skills: [],
      supports: [],
      uniques: [],
    });
  });
});

describe(similarBuildsSearch, () => {
  it("puts the main skill, skills, and supports in the skills parameter", () => {
    expect(similarBuildsSearch("poe1", "settlers", FILTERS)).toStrictEqual({
      classes: ["Juggernaut"],
      game: "poe1",
      items: ["Ventor's Gamble"],
      keystones: ["Resolute Technique"],
      league: "settlers",
      skills: ["Cyclone", "Blood Rage", "Brutality Support"],
    });
  });

  it("searches without a skill when no main skill is selected", () => {
    const selection = { ...defaultSimilarSelection(FILTERS), mainSkill: undefined };
    expect(similarBuildsSearch("poe2", "vaal", selection).skills).toStrictEqual([]);
  });
});
