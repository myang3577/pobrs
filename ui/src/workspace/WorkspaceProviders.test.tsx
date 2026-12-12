import type { BuildView, ViewStateChange } from "../backend/types";
import type { ComponentProps, JSX } from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { Tab } from "./props";
import { VALID_BUILD_VIEW } from "../testing/fixtures/build-view";
import type { Workbench } from "../state/use-workbench";
import { WorkspaceProviders } from "./WorkspaceProviders";
import { parseBuildView } from "../backend/validate/build-view";
import { useShowDiffs } from "../shared/diff-visibility/diff-visibility";

const QUERIES: ComponentProps<typeof WorkspaceProviders>["queries"] = {
  buildRevision: 1,
  compareItem: vi.fn<Workbench["compareItem"]>(),
  itemCard: vi.fn<Workbench["itemCard"]>(),
  rankItems: vi.fn<Workbench["rankItems"]>(),
};

function Shown(): JSX.Element {
  return <output aria-label="Diffs">{String(useShowDiffs())}</output>;
}

function renderTab(
  tab: Tab,
  build: BuildView,
): ReturnType<typeof vi.fn<(change: ViewStateChange) => void>> {
  const onSetViewState = vi.fn<(change: ViewStateChange) => void>();
  render(
    <WorkspaceProviders build={build} tab={tab} queries={QUERIES} onSetViewState={onSetViewState}>
      <Shown />
    </WorkspaceProviders>,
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
    const onSetViewState = renderTab("Tree", buildWith(false, true));
    expect(screen.getByLabelText("Diffs").textContent).toBe("false");
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    expect(screen.getByLabelText("Diffs").textContent).toBe("true");
    expect(onSetViewState).toHaveBeenCalledWith({ kind: "tree_stat_differences", show: true });
  });

  it("shows the toggle of the items on the Items tab", () => {
    const onSetViewState = renderTab("Items", buildWith(true, false));
    expect(screen.getByLabelText("Diffs").textContent).toBe("false");
    fireEvent.keyDown(document.body, { ctrlKey: true, key: "d" });
    expect(onSetViewState).toHaveBeenCalledWith({ kind: "item_stat_differences", show: true });
  });
});
