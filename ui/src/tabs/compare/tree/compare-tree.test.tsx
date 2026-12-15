// Test bodies read as one sequence of user steps. Node IDs and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { BuildDiff } from "../../../backend/types";
import { compareTreeDiff } from "./compare-diff";
import { treeNodeView } from "../../../testing/fixtures/tree-node";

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

function hasNode(nodes: readonly number[] | undefined, id: number): boolean {
  return nodes?.includes(id) === true;
}

describe("compare tree", () => {
  it("renders split build headers, overlay on its own row, and search-only footers", async () => {
    await renderLoadedPoe1();
    await openComparedTree();
    const header = await screen.findByRole("group", { name: "Compared trees" });
    const overlay = within(header).getByRole<HTMLInputElement>("checkbox", {
      name: "Overlay comparison",
    });
    expect({
      names: [...header.querySelectorAll(".compare-tree-build-name")].map((el) => el.textContent),
      overlayChecked: overlay.checked,
      overlayInOwnRow: overlay.closest(".compare-tree-overlay-row") !== null,
    }).toStrictEqual({
      names: ["Your Build", "Imported build"],
      overlayChecked: true,
      overlayInOwnRow: true,
    });
    expect({
      hasManageButton: screen.queryByRole("button", { name: "Manage..." }) !== null,
      hasResetButton: screen.queryByRole("button", { name: "Reset view" }) !== null,
      searches: screen.getAllByPlaceholderText("Search").length,
      trees: screen.getAllByRole("region", { name: "Tree" }).length,
    }).toStrictEqual({
      hasManageButton: false,
      hasResetButton: false,
      searches: 1,
      trees: 1,
    });

    fireEvent.click(overlay);
    expect({
      hasPrevButton: screen.queryByRole("button", { name: "Prev" }) !== null,
      searches: screen.getAllByPlaceholderText("Search").length,
      trees: screen.getAllByRole("region", { name: "Tree" }).length,
    }).toStrictEqual({
      hasPrevButton: false,
      searches: 2,
      trees: 2,
    });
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

  it("keeps PoE 1 mastery overrides and PoE 2 weapon-set diffs in overlay mode", () => {
    const tree: BuildDiff["tree"] = {
      added_masteries: [],
      added_nodes: [1],
      ascendancy_changed: false,
      changed_jewels: [5],
      changed_masteries: [{ from_effect: 1, node_id: 4, to_effect: 2 }],
      changed_overrides: [6, 8],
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
    const graph = {
      edges: [],
      nodes: [
        treeNodeView({ id: 6, kind: "mastery", name: "Life Mastery" }),
        treeNodeView({ id: 8, kind: "normal", name: "Strength" }),
      ],
      version: "3_30",
    };
    expect(compareTreeDiff(diff, "poe1", graph)).toStrictEqual({
      ...tree,
      changed_overrides: [6],
      weapon_set_diffs: [],
    });
    expect(compareTreeDiff(diff, "poe2", graph)).toStrictEqual({
      ...tree,
      changed_overrides: [],
      weapon_set_diffs: tree.weapon_set_diffs,
    });
  });

  it("applies passive node edits on the compared build without changing the active build", async () => {
    const client = await renderLoadedPoe1();
    const before = await currentBuild(client);
    const added = await client.addComparedBuild(OTHER_XML, "Rival");
    const hadNode2 = hasNode(added.build?.allocated_nodes, 2);
    const toggled = await client.editComparedBuild(0, {
      kind: "toggle_node",
      node_id: 2,
      weapon_set: 0,
    });
    const afterPrimary = await currentBuild(client);
    expect(hasNode(toggled.build?.allocated_nodes, 2)).toBe(!hadNode2);
    expect(afterPrimary.allocated_nodes).toStrictEqual(before.allocated_nodes);
  });
});
