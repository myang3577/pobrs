import type { BuildView, ViewStateChange } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { BuildDiffVisibility } from "./BuildDiffVisibility";
import type { JSX } from "react";
import { VALID_BUILD_VIEW } from "../../testing/fixtures/build-view";
import { parseBuildView } from "../../backend/validate/build-view";
import { useShowDiffs } from "./diff-visibility";

type SetViewState = (change: ViewStateChange) => void;

function Shown(): JSX.Element {
  return <output aria-label="Diffs">{String(useShowDiffs())}</output>;
}

function renderPanel(tree: boolean, build: BuildView): ReturnType<typeof vi.fn<SetViewState>> {
  const onSetViewState = vi.fn<SetViewState>();
  render(
    <BuildDiffVisibility build={build} tree={tree} onSetViewState={onSetViewState}>
      <Shown />
    </BuildDiffVisibility>,
  );
  return onSetViewState;
}

function buildWith(treeShown: boolean, itemsShown: boolean): BuildView {
  const build = parseBuildView(VALID_BUILD_VIEW, "test");
  const tree_view = { ...build.view_state.tree_view, show_stat_differences: treeShown };
  return {
    ...build,
    view_state: { ...build.view_state, show_item_stat_differences: itemsShown, tree_view },
  };
}

describe("the stat difference toggles of the build", () => {
  it("shows the toggle of the tree view on the Tree tab and keeps Ctrl+D in the build", () => {
    const onSetViewState = renderPanel(true, buildWith(false, true));
    expect(screen.getByLabelText("Diffs").textContent).toBe("false");
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    expect(screen.getByLabelText("Diffs").textContent).toBe("true");
    expect(onSetViewState).toHaveBeenCalledWith({ kind: "tree_stat_differences", show: true });
  });

  it("shows the toggle of the items on the other tabs", () => {
    const onSetViewState = renderPanel(false, buildWith(true, false));
    expect(screen.getByLabelText("Diffs").textContent).toBe("false");
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    expect(onSetViewState).toHaveBeenCalledWith({ kind: "item_stat_differences", show: true });
  });
});
