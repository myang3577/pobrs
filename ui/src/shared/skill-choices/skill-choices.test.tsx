// Test fixtures and sequential interaction steps read clearer inline.
/* oxlint-disable eslint/max-statements, unicorn/no-null */

// Props and choices are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { SkillChoiceControls } from "./SkillChoiceControls";
import type { SkillChoices } from "../../backend/types/skill-choices";

const NO_CHOICES: SkillChoices = {
  mines: null,
  minion: null,
  part: 1,
  parts: [],
  stages: null,
  stat_set: 1,
  stat_sets: [],
};

function optionTexts(label: string): readonly (string | null)[] {
  const select = screen.getByLabelText<HTMLSelectElement>(label);
  return [...select.options].map((option) => option.textContent);
}

function choose(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function renderControls(choices: SkillChoices): ReturnType<typeof vi.fn> {
  const onChange = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(<SkillChoiceControls choices={choices} name="Main skill" onChange={onChange} />);
  return onChange;
}

describe("skill choice controls", () => {
  it("shows no controls for a skill without choices", () => {
    renderControls(NO_CHOICES);
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.queryByRole("spinbutton")).toBeNull();
  });

  it("selects the part, the stat set, the stages, and the mines", async () => {
    const onChange = renderControls({
      ...NO_CHOICES,
      mines: 0,
      parts: ["Arrow", "Explosion"],
      stages: 3,
      stat_sets: ["Hit", "Burn"],
    });
    expect(optionTexts("Main skill part")).toStrictEqual(["Arrow", "Explosion"]);
    choose("Main skill part", "2");
    choose("Main skill stat set", "2");
    const mines = screen.getByLabelText<HTMLInputElement>("Main skill active mines");
    expect(mines.value).toBe("");
    fireEvent.change(mines, { target: { value: "5" } });
    fireEvent.blur(mines);
    const stages = screen.getByLabelText<HTMLInputElement>("Main skill stages");
    expect(stages.value).toBe("3");
    fireEvent.change(stages, { target: { value: "" } });
    fireEvent.blur(stages);
    await waitFor(() => {
      expect(onChange.mock.calls.map(([update]: unknown[]) => update)).toStrictEqual([
        { skill_part: 2 },
        { stat_set: 2 },
        { mines: 5 },
        { stages: null },
      ]);
    });
  });

  it("selects the minion, its skill, and the stat set of the skill", () => {
    const onChange = renderControls({
      ...NO_CHOICES,
      minion: {
        options: [
          { id: "Wolf", name: "Great Wolf" },
          { id: "Bear", name: "Great Bear" },
        ],
        selected: "Bear",
        skill: 2,
        skills: ["Bite", "Roar"],
        source: "skill",
        stat_set: 1,
        stat_sets: ["Roar", "Aftershock"],
      },
    });
    expect(screen.getByLabelText<HTMLSelectElement>("Main skill minion").value).toBe("Bear");
    choose("Main skill minion", "Wolf");
    choose("Main skill minion skill", "1");
    choose("Main skill minion stat set", "2");
    expect(onChange.mock.calls).toStrictEqual([
      [{ minion: "Wolf" }],
      [{ minion_skill: 1 }],
      [{ minion_stat_set: 2 }],
    ]);
  });

  it("selects the item set of a minion that wears one", () => {
    const onChange = renderControls({
      ...NO_CHOICES,
      minion: {
        options: [
          { id: "1", name: "Default Item Set" },
          { id: "4", name: "Guardian" },
        ],
        selected: "1",
        skill: 1,
        skills: ["Slam"],
        source: "item_sets",
        stat_set: 1,
        stat_sets: [],
      },
    });
    choose("Main skill minion", "4");
    expect(onChange).toHaveBeenCalledWith({ minion_item_set: 4 });
    expect(screen.queryByLabelText("Main skill minion skill")).toBeNull();
  });
});
