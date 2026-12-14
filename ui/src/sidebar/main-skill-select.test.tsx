// Group positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Builds and groups are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, SkillGroupView } from "../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { LoadGemStates } from "../tabs/skills/group-header/SkillGroupTooltip";
import { MainSkillSelect } from "./MainSkillSelect";
import { buildWithCrown } from "../testing/fixtures/crown";
import { createElement } from "react";
import { mockGemStates } from "../backend/mock-build/gems/options";
import { plainGem } from "../testing/fixtures/gems";
import { withGrantedGroups } from "../backend/mock-build/gems/granted-groups";

/** Loads the gem states of the mock backend. */
function mockStates(build: BuildView): LoadGemStates {
  return async (index) => {
    await Promise.resolve();
    return mockGemStates(build, index);
  };
}

function renderSelect(
  build: BuildView,
  loadGemStates: LoadGemStates = mockStates(build),
): ReturnType<typeof vi.fn> {
  const onSelect = vi.fn<(group: number) => void>();
  render(createElement(MainSkillSelect, { build, buildRevision: 1, loadGemStates, onSelect }));
  return onSelect;
}

const [CROWN_GROUP] = buildWithCrown("poe1").skills;

/** A group of the fixture with the label `label` and the gems `gems`. */
function group(label: string | null, gems: SkillGroupView["gems"]): SkillGroupView {
  if (CROWN_GROUP === undefined) {
    throw new Error("the fixture has no group");
  }
  return { ...CROWN_GROUP, gems, label };
}

function optionTexts(): readonly (string | null)[] {
  const select = screen.getByLabelText<HTMLSelectElement>("Main skill");
  return [...select.options].map((option) => option.textContent);
}

describe("main skill selector", () => {
  it("lists the group of an item by its skill and selects it", () => {
    const build = withGrantedGroups(buildWithCrown("poe1"));
    const onSelect = renderSelect(build);
    expect(screen.getByText("Main Skill:")).toBeDefined();
    const select = screen.getByLabelText<HTMLSelectElement>("Main skill");
    const envy = within(select).getByRole<HTMLOptionElement>("option", { name: "Envy" });
    fireEvent.change(select, { target: { value: envy.value } });
    expect(onSelect).toHaveBeenCalledWith(build.skills.length);
  });

  it("names the groups as upstream's displayLabel", () => {
    const support = { ...plainGem("Added Fire Damage Support"), is_support: true };
    const disabled = { ...plainGem("Arc"), enabled: false };
    const skills = [
      group("My Label", [plainGem("Fireball")]),
      group(" ", [plainGem("Fireball"), support, plainGem("Frostbolt"), disabled]),
      group(null, [support]),
    ];
    renderSelect({ ...buildWithCrown("poe1"), skills });
    expect(optionTexts()).toStrictEqual(["My Label", "Fireball, Frostbolt", "<No active skills>"]);
  });

  it("names the list of a build without groups", () => {
    renderSelect({ ...buildWithCrown("poe1"), skills: [] });
    expect(optionTexts()).toStrictEqual(["<No skills added yet>"]);
  });

  it("shows the tooltip of the main group on hover", async () => {
    const build = withGrantedGroups(buildWithCrown("poe1"));
    const loadGemStates = vi.fn<LoadGemStates>(mockStates(build));
    renderSelect(build, loadGemStates);
    fireEvent.mouseEnter(screen.getByLabelText("Main skill"));
    await expect(screen.findByRole("tooltip")).resolves.toBeDefined();
    expect(loadGemStates).toHaveBeenCalledWith(build.main_socket_group - 1);
  });
});
