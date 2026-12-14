// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

import type { TreeGraphView, TreeVersions } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { TreeTab } from "../../TreeTab";
import type { TreeTabProps } from "../../TreeTab";
import { createElement } from "react";
import { installFakeCanvas } from "../../../testing/fake-canvas";

function treeOf(version: string): TreeGraphView {
  return {
    edges: [],
    nodes: [
      {
        ascendancy: false,
        ascendancy_name: null,
        granted_skills: [],
        id: 1,
        kind: "start",
        mastery_effects: [],
        name: "Start",
        stats: [],
        unsupported_lines: [],
        x: 0,
        y: 0,
      },
    ],
    version,
  };
}

function versionsOf(active: string): TreeVersions {
  return {
    active,
    options: [
      { label: "3.29", version: "3_29" },
      { label: "3.30", version: "3_30" },
    ],
    target: "3_30",
  };
}

function noop(): void {
  // The test does not click nodes.
}

function propsOf(version: string): TreeTabProps {
  return {
    allocated: [],
    buildRevision: 0,
    game: "poe1",
    hasBuild: true,
    onPreviewNode: undefined,
    onToggleNode: noop,
    tree: treeOf(version),
    treeVersions: {
      handleConvert: vi
        .fn<(version: string, keep: boolean) => Promise<boolean>>()
        .mockResolvedValue(true),
      handleConvertAll: noop,
      versions: versionsOf(version),
    },
  };
}

function renderTab(version: string): ReturnType<typeof render> {
  installFakeCanvas();
  return render(createElement(TreeTab, propsOf(version)));
}

describe("the Tree Converted message", () => {
  it("stays open while the tree of the converted spec loads, as upstream", async () => {
    const { rerender } = renderTab("3_29");
    const oldCanvas = screen.getByLabelText("Passive tree");
    fireEvent.click(screen.getByRole("button", { name: "Convert to 3.30" }));
    await screen.findByRole("dialog", { name: "Tree Converted" });

    // The new tree version remounts the tree canvas and the tree bar.
    rerender(createElement(TreeTab, propsOf("3_30")));
    expect(screen.getByLabelText("Passive tree")).not.toBe(oldCanvas);
    const message = screen.getByRole("dialog", { name: "Tree Converted" });
    expect(within(message).getByText(/The tree has been converted to 3\.30\./u)).toBeDefined();
    fireEvent.click(within(message).getByRole("button", { name: "Ok" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
