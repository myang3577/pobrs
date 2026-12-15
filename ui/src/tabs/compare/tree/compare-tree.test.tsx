// Test bodies read as one sequence of user steps. Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { BuildDiff } from "../../../backend/types";
import { compareTreeDiff } from "./compare-diff";

const OTHER_XML = '<PathOfBuilding><Build level="42"/></PathOfBuilding>';

async function openComparedTree(): Promise<void> {
  openTab("Compare");
  fireEvent.click(screen.getByRole("button", { name: "Import..." }));
  const dialog = await screen.findByRole("dialog", { name: "Import Comparison Build" });
  fireEvent.change(within(dialog).getByLabelText("Build code or URL"), {
    target: { value: OTHER_XML },
  });
  fireEvent.click(within(dialog).getByRole("button", { name: "Import" }));
  const views = await screen.findByRole("tablist", { name: "Compare views" });
  fireEvent.click(within(views).getByRole("tab", { name: "Tree" }));
}

describe("compare tree", () => {
  it("draws the compared build on the active tree or shows both trees", async () => {
    await renderLoadedPoe1();
    await openComparedTree();
    const overlay = await screen.findByRole<HTMLInputElement>("checkbox", {
      name: "Overlay comparison",
    });
    expect(overlay.checked).toBe(true);
    expect(screen.getAllByRole("region", { name: "Tree" })).toHaveLength(1);
    fireEvent.click(overlay);
    expect(screen.getAllByRole("region", { name: "Tree" })).toHaveLength(2);
  });

  it("copies the compared tree to the active build and uses the copy", async () => {
    const client = await renderLoadedPoe1();
    const before = await currentBuild(client);
    await openComparedTree();
    fireEvent.click(await screen.findByRole("button", { name: "Copy tree" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.tree_specs).toHaveLength(before.tree_specs.length + 1);
      expect(build.tree_specs.at(-1)?.title).toMatch(/\(Compared\)$/u);
      expect(build.active_spec).toBe(before.active_spec);
    });
    fireEvent.click(screen.getByRole("button", { name: "Copy and use" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.tree_specs).toHaveLength(before.tree_specs.length + 2);
      expect(build.active_spec).toBe(build.tree_specs.at(-1)?.id);
    });
    const select = screen.getByLabelText<HTMLSelectElement>("Tree set of the active build");
    expect(within(select).getAllByRole("option")).toHaveLength(before.tree_specs.length + 2);
  });

  it("puts the tree version of each build after its tree set, as upstream", async () => {
    await renderLoadedPoe1();
    await openComparedTree();
    const bar = await screen.findByRole("group", { name: "Compared trees" });
    const selects = within(bar)
      .getAllByRole<HTMLSelectElement>("combobox")
      .map((select) => [select.getAttribute("aria-label"), select.value]);
    expect(selects).toStrictEqual([
      ["Tree set of the active build", "1"],
      ["Tree version of the active build", "3_30"],
      ["Tree set of the compared build", "1"],
      ["Tree version of the compared build", "3_30"],
    ]);
  });

  it("keeps only the node, mastery, and jewel changes of upstream", () => {
    const tree: BuildDiff["tree"] = {
      added_masteries: [],
      added_nodes: [1],
      ascendancy_changed: false,
      changed_jewels: [5],
      changed_masteries: [{ from_effect: 1, node_id: 4, to_effect: 2 }],
      changed_overrides: [6],
      class_changed: false,
      removed_masteries: [],
      removed_nodes: [2],
      shared_node_count: 3,
      weapon_set_diffs: [{ added_nodes: [7], removed_nodes: [], set_number: 1 }],
    };
    const diff: BuildDiff = {
      config: [],
      items: [],
      level_base: 1,
      level_target: 1,
      same_game: true,
      skills: [],
      stats: [],
      tree,
      weapon_set_base: 1,
      weapon_set_target: 1,
    };
    expect(compareTreeDiff(diff)).toStrictEqual({
      ...tree,
      changed_overrides: [],
      weapon_set_diffs: [],
    });
  });
});
