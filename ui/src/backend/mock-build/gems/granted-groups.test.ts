// Group numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, Game } from "../../types";
import { CROWN_ID, buildWithCrown } from "../../../testing/fixtures/crown";
import { describe, expect, it } from "vitest";
import { demoSkillGroups } from "../skill-groups";
import { withGrantedGroups } from "./granted-groups";

function withCrown(game: Game): BuildView {
  return withGrantedGroups(buildWithCrown(game));
}

function withoutCrown(build: BuildView): BuildView {
  return withGrantedGroups({ ...build, items: build.items.filter((item) => item.id !== CROWN_ID) });
}

describe("groups of granted skills in the mock backend", () => {
  it("adds the group of a skill that an equipped item grants", () => {
    const build = withCrown("poe1");
    const group = build.skills.at(-1);
    expect(group?.source).toBe(`Item:${CROWN_ID}:Cold Crown, Iron Crown`);
    expect(group?.granted_by).toStrictEqual({ name: "Cold Crown, Iron Crown" });
    expect(group?.active_skills).toStrictEqual(["Envy"]);
    expect(withGrantedGroups(build)).toBe(build);
  });

  it("removes the group with its item, and keeps the main group number in the list", () => {
    const build = { ...withCrown("poe1"), main_socket_group: 2 };
    const without = withoutCrown(build);
    expect(without.skills).toHaveLength(build.skills.length - 1);
    expect(without.main_socket_group).toBe(1);
  });

  it("moves the PoE 2 main group with its group", () => {
    const crown = withCrown("poe2");
    const plain = demoSkillGroups("poe2", true);
    const build = { ...crown, main_socket_group: 3, skills: [...crown.skills, ...plain] };
    const without = withoutCrown(build);
    expect(without.skills).toHaveLength(2);
    expect(without.skills.at(1)).toBe(plain.at(0));
    expect(without.main_socket_group).toBe(2);
  });
});
