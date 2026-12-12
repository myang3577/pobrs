import type { BuildView, IpcClient, ViewStateChange } from "../types";
import { DEFAULT_VIEW_STATE, withViewChange } from "./view-state";
import { describe, expect, it } from "vitest";
import { VALID_BUILD_VIEW } from "../../testing/fixtures/build-view";
import { createMockClient } from "../mock-backend";
import { parseBuildView } from "../validate/build-view";

function build(): BuildView {
  return parseBuildView(VALID_BUILD_VIEW, "test");
}

describe("the view state of a build", () => {
  it("has the defaults of a new build of upstream", () => {
    expect(build().view_state).toStrictEqual(DEFAULT_VIEW_STATE);
  });

  it("changes one part of the tree view at a time", () => {
    const camera = withViewChange(build(), {
      kind: "tree_camera",
      zoom_level: 5,
      zoom_x: 10,
      zoom_y: -4,
    });
    const searched = withViewChange(camera, { kind: "tree_search", search: "life" });
    const hidden = withViewChange(searched, { kind: "tree_stat_differences", show: false });
    expect(hidden.view_state.tree_view).toStrictEqual({
      search: "life",
      show_stat_differences: false,
      zoom_level: 5,
      zoom_x: 10,
      zoom_y: -4,
    });
    expect(hidden.view_state.show_item_stat_differences).toBe(true);
  });

  it("keeps the toggle of the items and the skill of the Calcs tab", () => {
    const items = withViewChange(build(), { kind: "item_stat_differences", show: false });
    const calcs = withViewChange(items, {
      buff_mode: "combat",
      kind: "calcs_skill",
      show_minion: true,
      skill_number: 2,
    });
    expect(calcs.view_state.show_item_stat_differences).toBe(false);
    expect(calcs.view_state.calcs).toStrictEqual({
      buff_mode: "combat",
      show_minion: true,
      skill_number: 2,
    });
  });
});

/** Whether the build is unsaved after `change`. */
async function dirtyAfter(
  client: Readonly<Pick<IpcClient, "setViewState">>,
  change: ViewStateChange,
): Promise<boolean> {
  const { is_dirty } = await client.setViewState(change);
  return is_dirty;
}

describe("the unsaved state after a change of the view state", () => {
  it("is unsaved while the tree search or the Calcs skill differs from the saved build", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/mock/poe1");
    await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>', "new");
    await client.saveBuild("View");
    const calcs = { buff_mode: "combat", show_minion: false, skill_number: 1 } as const;
    const dirty = [
      await dirtyAfter(client, { kind: "tree_camera", zoom_level: 5, zoom_x: 1, zoom_y: 2 }),
      await dirtyAfter(client, { kind: "tree_search", search: "life" }),
      await dirtyAfter(client, { kind: "tree_search", search: "" }),
      await dirtyAfter(client, { kind: "calcs_skill", ...calcs }),
    ];
    expect(dirty).toStrictEqual([false, true, false, true]);
  });
});
