// Tests read as one sequence of user steps.

// Part numbers and indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock backend and IPC use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Test mocks require async signatures without await.

import type { BuildView, GemView } from "../../backend/types";
import { currentBuild, renderLoadedPoe1 } from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { GemRow } from "./gem-row/GemRow";
import { setGemSkillPart } from "../../backend/mock-edits";

const TORNADO: GemView = {
  corruption: null,
  count: 1,
  enabled: true,
  is_granted: false,
  is_support: false,
  level: 20,
  name_spec: "Tornado Shot",
  part_count: 3,
  quality: 0,
  skill_mine_count: null,
  skill_part: null,
  skill_stage_count: null,
  vaal_skills: [],
};

function renderRow(gem: Readonly<GemView>): ReturnType<typeof vi.fn<() => Promise<boolean>>> {
  const action = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const onSetGemSkillPart = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <ul>
      <GemRow
        game="poe1"
        gem={gem}
        groupIndex={2}
        gemIndex={1}
        onToggleGem={action}
        onUpdateGem={action}
        onSetGemSkillPart={onSetGemSkillPart}
        onRemoveGem={action}
      />
    </ul>,
  );
  return onSetGemSkillPart;
}

async function buildWithTornado(): Promise<BuildView> {
  const build = await currentBuild(await renderLoadedPoe1());
  const [group] = build.skills;
  if (group === undefined) {
    throw new Error("missing group");
  }
  return { ...build, skills: [{ ...group, gems: [TORNADO] }] };
}

describe("gem skill part selector", () => {
  it("lists the parts and selects the first one by default", () => {
    renderRow(TORNADO);
    const select = screen.getByLabelText<HTMLSelectElement>("Part of Tornado Shot");
    expect([...select.options].map((option) => option.value)).toStrictEqual(["1", "2", "3"]);
    expect(select.value).toBe("1");
  });

  it("shows the selected part and reports a new one", async () => {
    const onSetGemSkillPart = renderRow({ ...TORNADO, skill_part: 2 });
    const select = screen.getByLabelText<HTMLSelectElement>("Part of Tornado Shot");
    expect(select.value).toBe("2");
    fireEvent.change(select, { target: { value: "3" } });
    await vi.waitFor(() => {
      expect(onSetGemSkillPart).toHaveBeenCalledExactlyOnceWith(2, 1, 3);
    });
  });

  it("shows the nearest part for an imported part outside the part count", () => {
    renderRow({ ...TORNADO, skill_part: 5 });
    expect(screen.getByLabelText<HTMLSelectElement>("Part of Tornado Shot").value).toBe("3");
  });

  it("is hidden for a gem with at most one part", () => {
    renderRow({ ...TORNADO, part_count: 1 });
    expect(screen.queryByLabelText("Part of Tornado Shot")).toBeNull();
    renderRow({ ...TORNADO, part_count: 0 });
    expect(screen.queryByLabelText("Part of Tornado Shot")).toBeNull();
  });
});

describe("mock skill part edit", () => {
  it("sets the part and rejects parts outside the part count", async () => {
    const build = await buildWithTornado();
    const edited = setGemSkillPart(build, [0, 0], 3);
    expect(edited.skills[0]?.gems[0]?.skill_part).toBe(3);
    expect(() => setGemSkillPart(build, [0, 0], 0)).toThrow("skill part 0");
    expect(() => setGemSkillPart(build, [0, 0], 4)).toThrow("skill part 4");
    expect(() => setGemSkillPart(build, [0, 5], 1)).toThrow("gem 5");
    expect(() => setGemSkillPart(build, [9, 0], 1)).toThrow("skill group 9");
  });
});
