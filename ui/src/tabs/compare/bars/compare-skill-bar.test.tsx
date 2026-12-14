// Test fixtures mirror BuildView shapes and use 1-based skill indices.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Props and DOM nodes are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, SkillGroupView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import { CompareSkillBar } from "./CompareSkillBar";
import { demoBuild } from "../../../backend/mock-demo";

const NO_EDIT = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);

function optionTexts(select: HTMLSelectElement): (string | null)[] {
  return within(select)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

function firstSkillGroup(build: BuildView): SkillGroupView {
  const [group] = build.skills;
  if (group === undefined) {
    throw new Error("expected demo skill group");
  }
  return group;
}

describe("compare skill bar", () => {
  it("renders Stat Set before Part and shows visible labels only for Skill:, Stages:, and Mines:", () => {
    const build = {
      ...demoBuild("poe2", true),
      skill_choices: {
        mines: 2,
        minion: {
          options: [{ id: "Wolf", name: "Great Wolf" }],
          selected: "Wolf",
          skill: 1,
          skills: ["Bite", "Roar"],
          source: "skill" as const,
          stat_set: 1,
          stat_sets: ["Hit", "Bleed"],
        },
        part: 1,
        parts: ["Arrow", "Explosion"],
        stages: 3,
        stat_set: 1,
        stat_sets: ["First Set", "Second Set"],
      },
    };
    const { container } = render(<CompareSkillBar build={build} onEdit={NO_EDIT} />);
    const statSet = screen.getByLabelText("Compared skill stat set");
    const part = screen.getByLabelText("Compared skill part");
    expect(Boolean(statSet.compareDocumentPosition(part) & Node.DOCUMENT_POSITION_FOLLOWING)).toBe(
      true,
    );

    const visibleLabels = [...container.querySelectorAll("label > span:not(.visually-hidden)")].map(
      (span) => span.textContent,
    );
    expect(visibleLabels).toStrictEqual(["Skill:", "Stages:", "Mines:"]);
    expect([
      screen.getByLabelText("Compared skill minion"),
      screen.getByLabelText("Compared skill minion skill"),
      screen.getByLabelText("Compared skill minion stat set"),
    ]).toHaveLength(3);
  });

  it("lists the display label of each group, not its active skill choices", () => {
    const base = demoBuild("poe1", true);
    const template = firstSkillGroup(base);
    const build = {
      ...base,
      skills: [
        {
          ...template,
          active_skills: ["Vaal Fireball", "Fireball", "Arc"],
          display_label: "Vaal Fireball, Arc",
          label: null,
        },
        { ...template, active_skills: [], display_label: "<No active skills>", label: null },
      ],
    };
    const { rerender } = render(<CompareSkillBar build={build} onEdit={NO_EDIT} />);
    const select = screen.getByLabelText<HTMLSelectElement>("Compared main skill");
    expect(optionTexts(select)).toStrictEqual(["Vaal Fireball, Arc", "<No active skills>"]);

    rerender(<CompareSkillBar build={{ ...base, skills: [] }} onEdit={NO_EDIT} />);
    expect(
      optionTexts(screen.getByLabelText<HTMLSelectElement>("Compared main skill")),
    ).toStrictEqual(["<No skills added yet>"]);
  });
});
