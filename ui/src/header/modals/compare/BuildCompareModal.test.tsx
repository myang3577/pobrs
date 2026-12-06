// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, createDeferred, evaluatedBuild } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { BuildCompareModal } from "./BuildCompareModal";
import type { BuildDiff } from "../../../backend/types";

const EMPTY_TREE: BuildDiff["tree"] = {
  added_masteries: [],
  added_nodes: [],
  ascendancy_changed: false,
  changed_masteries: [],
  class_changed: false,
  removed_masteries: [],
  removed_nodes: [],
  shared_node_count: 4,
  weapon_set_diffs: [],
};

const DIFF: BuildDiff = {
  config: [],
  items: [
    {
      base_active: true,
      base_summary: null,
      kind: "added",
      slot: "Ring 1",
      target_active: true,
      target_summary: {
        base_name: "Steel Ring",
        item_id: 1,
        name: "Doom Bite",
        rarity: "RARE",
        raw_text_changed: false,
      },
    },
  ],
  level_base: 90,
  level_target: 85,
  same_game: true,
  skills: [
    {
      base_enabled: true,
      base_full_dps: false,
      gem_diffs: [
        {
          base_enabled: true,
          base_level: 19,
          base_quality: 0,
          kind: "changed",
          name: "Cleave",
          target_enabled: true,
          target_level: 20,
          target_quality: 20,
        },
      ],
      index: 1,
      kind: "changed",
      label: "Cleave",
      target_enabled: true,
      target_full_dps: true,
    },
  ],
  stats: [{ base_value: 200, delta: 50, key: "Life", relative_delta: 0.25, target_value: 250 }],
  tree: {
    ...EMPTY_TREE,
    added_nodes: [5, 6],
    ascendancy_changed: true,
    changed_masteries: [{ from_effect: 1, node_id: 9, to_effect: 2 }],
    removed_nodes: [2],
  },
  use_second_weapon_set_base: false,
  use_second_weapon_set_target: false,
};

type Compare = (name: string) => Promise<BuildDiff>;

function openSection(name: RegExp): HTMLElement {
  fireEvent.click(screen.getByRole("tab", { name }));
  return screen.getByRole("tabpanel");
}

function cellTexts(panel: HTMLElement): readonly string[] {
  return within(panel)
    .getAllByRole("cell")
    .map((cell) => cell.textContent);
}

/** Renders the modal for the saved build `name` and waits for the section tabs. */
async function renderDiff(diff: BuildDiff, name = "Alpha"): Promise<Compare> {
  const build = await evaluatedBuild(POE1_XML);
  const compare = vi.fn<Compare>().mockResolvedValue(diff);
  render(
    <BuildCompareModal name={name} build={build} compare={compare} onClose={vi.fn<() => void>()} />,
  );
  await screen.findByRole("tablist");
  return compare;
}

describe("build compare modal", () => {
  it("requests the diff and shows each section with its change count", async () => {
    const compare = await renderDiff(DIFF);

    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toStrictEqual([
      "Stats (1)",
      "Tree (4)",
      "Items (1)",
      "Skills (1)",
      "Config (0)",
    ]);
    expect(compare).toHaveBeenCalledExactlyOnceWith("Alpha");
    expect(cellTexts(screen.getByRole("tabpanel"))).toStrictEqual([
      "Life",
      "200",
      "250",
      "+50",
      "+25%",
    ]);
    expect(cellTexts(openSection(/^Items/u))).toStrictEqual(["Ring 1", "Added", "—", "Doom Bite"]);
    expect(openSection(/^Config/u).textContent).toBe("No structural differences");
  });

  it("lists tree and skill changes", async () => {
    await renderDiff(DIFF);

    const tree = within(openSection(/^Tree/u))
      .getAllByRole("listitem")
      .map((line) => line.textContent);
    expect(tree).toStrictEqual([
      "Ascendancy changed",
      "+2 added: 5, 6",
      "-1 removed: 2",
      "Mastery 9: effect 1 → 2",
    ]);
    const skills = openSection(/^Skills/u).textContent;
    expect(skills).toContain("Cleave: Changed · Lv 19 → 20 · Q 0 → 20");
    expect(skills).toContain("Full DPS No → Yes");
  });

  it("shows the error of a failed comparison", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const compare = vi.fn<Compare>().mockRejectedValue(new Error("saved build 'Gone' not found"));
    render(
      <BuildCompareModal
        name="Gone"
        build={build}
        compare={compare}
        onClose={vi.fn<() => void>()}
      />,
    );

    expect(screen.getByRole("status").textContent).toBe("Comparing builds…");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toBe("saved build 'Gone' not found");
    expect(screen.queryByRole("tablist")).toBeNull();
  });

  it("drops the result of an older request", async () => {
    const build = await evaluatedBuild(POE1_XML);
    const first = createDeferred<BuildDiff>();
    const second = createDeferred<BuildDiff>();
    const compare = vi
      .fn<Compare>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const onClose = vi.fn<() => void>();
    const { rerender } = render(
      <BuildCompareModal name="Alpha" build={build} compare={compare} onClose={onClose} />,
    );
    rerender(<BuildCompareModal name="Beta" build={build} compare={compare} onClose={onClose} />);

    second.resolve({ ...DIFF, stats: [] });
    first.resolve(DIFF);
    const stats = await screen.findByRole("tab", { name: /^Stats/u });
    expect(stats.textContent).toBe("Stats (0)");
    expect(screen.getByRole("tabpanel").textContent).toBe("No structural differences");
    expect(screen.getByRole("dialog", { name: "Compare with Beta" })).toBeInstanceOf(HTMLElement);
  });
});
