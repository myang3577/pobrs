// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, IpcClient } from "../../../backend/types";
import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
} from "../../../testing/test-support";
import { describe, expect, it, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { selectTreeSpec, treeSets } from "../../../tabs/sets/set-test-support";
import { App } from "../../../App";
import { SpecSelect } from "./SpecSelect";
import type { TreeSpecTooltip } from "../../../backend/types/tree/specs";
import { createElement } from "react";
import { createMockClient } from "../../../backend/mock-backend";

const ONE_FETCH = 1;
const MAPPING = { id: 1, older_version: null, title: "Mapping" };
const LEVELING = { id: 2, older_version: null, title: "Leveling" };
const SETS = [MAPPING, LEVELING];

function tooltip(id: number): TreeSpecTooltip {
  let className = "Ranger";
  if (id === MAPPING.id) {
    className = "Marauder";
  }
  return {
    jewel_sockets: 0,
    row: {
      ascendancy_name: "None",
      class_name: className,
      id,
      points_used: 12,
      title: "Tree",
      version: "3.30",
      version_is_latest: true,
    },
    switch: { deltas: [], refund: { ascendancy_nodes: 2, gold: 12_345, passive_nodes: 1 } },
  };
}

async function loadTree(client: Readonly<IpcClient>): Promise<void> {
  render(createElement(App, { client }));
  await screen.findByText("Game data: Not Loaded");
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Tree");
}

async function switchTree(
  client: Readonly<Pick<IpcClient, "setActiveSpec">>,
  build: BuildView,
  set: { readonly position: "first" | "second"; readonly title: string },
): Promise<void> {
  vi.spyOn(client, "setActiveSpec").mockResolvedValue(build);
  selectTreeSpec(set.position);
  await waitFor(() => {
    expect(treeSets().textContent).toBe(set.title);
  });
}

function renderSpecSelect(options: {
  readonly loadSpecTooltip?: (id: number) => Promise<TreeSpecTooltip>;
  readonly onSelect?: () => Promise<boolean>;
}): void {
  render(
    createElement(SpecSelect, {
      active: MAPPING.id,
      loadSpecTooltip: options.loadSpecTooltip,
      onManageSpecs: vi.fn<() => void>(),
      onSelect: options.onSelect ?? vi.fn<() => Promise<boolean>>(),
      revision: "0:0",
      sets: SETS,
    }),
  );
}

async function openLevelingTooltip(): Promise<void> {
  const loadSpecTooltip = vi
    .fn<(id: number) => Promise<TreeSpecTooltip>>()
    .mockImplementation(async (id) => {
      await Promise.resolve();
      return tooltip(id);
    });
  renderSpecSelect({ loadSpecTooltip });
  fireEvent.click(screen.getByRole("combobox", { name: "Tree Spec" }));
  fireEvent.mouseOver(screen.getByRole("option", { name: "Leveling" }));
  await screen.findByText("Class: Ranger");
}

describe(SpecSelect, () => {
  it("shows the tooltip of each pointed option beside the open dropdown", async () => {
    await openLevelingTooltip();
    expect(screen.getByText("12,345 Gold")).toBeDefined();
    expect(screen.getByText("1 Passive node to be refunded.")).toBeDefined();
    expect(screen.getByText("2 Ascendancy nodes to be refunded.")).toBeDefined();
    expect(screen.getByRole("tooltip").parentElement).toBe(
      screen.getByRole("listbox", { name: "Tree Spec" }).parentElement,
    );
  });

  it("updates the open tooltip when moving to another option", async () => {
    await openLevelingTooltip();
    fireEvent.mouseOver(screen.getByRole("option", { name: "Mapping" }));
    await expect(screen.findByText("Class: Marauder")).resolves.toBeDefined();
  });

  it("lists the specs like upstream, with the version of an older tree", () => {
    render(
      createElement(SpecSelect, {
        active: 2,
        loadSpecTooltip: undefined,
        onManageSpecs: vi.fn<() => void>(),
        onSelect: vi.fn<() => Promise<boolean>>(),
        revision: "0:0",
        sets: [MAPPING, { id: 2, older_version: "3.29", title: "Old" }],
      }),
    );
    const select = screen.getByRole("combobox", { name: "Tree Spec" });
    expect(select.textContent).toBe("[3.29] Old");
    expect(screen.queryByText("Tree Spec")).toBeNull();
    fireEvent.click(select);
    expect(screen.getAllByRole("option").map((option) => option.textContent)).toStrictEqual([
      "Mapping",
      "[3.29] Old",
      "Manage trees... (ctrl-m)",
    ]);
  });

  it("focuses the combobox on mouse-open and handles ArrowDown and Escape", () => {
    const onSelect = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    renderSpecSelect({ onSelect });
    const select = screen.getByRole("combobox", { name: "Tree Spec" });
    fireEvent.click(select);
    expect(document.activeElement).toBe(select);
    const arrow = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "ArrowDown",
    });
    expect(select.dispatchEvent(arrow)).toBe(false);
    expect(onSelect).not.toHaveBeenCalled();
    fireEvent.keyDown(select, { key: "Escape" });
    expect(screen.queryByRole("listbox", { name: "Tree Spec" })).toBeNull();
  });

  it("closes on an outside pointer press even without blur", () => {
    renderSpecSelect({});
    fireEvent.click(screen.getByRole("combobox", { name: "Tree Spec" }));
    expect(screen.getByRole("listbox", { name: "Tree Spec" })).toBeDefined();
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("listbox", { name: "Tree Spec" })).toBeNull();
  });

  it("opens the manager from its dropdown entry by keyboard", () => {
    const onManageSpecs = vi.fn<() => void>();
    render(
      createElement(SpecSelect, {
        active: LEVELING.id,
        loadSpecTooltip: undefined,
        onManageSpecs,
        onSelect: vi.fn<() => Promise<boolean>>(),
        revision: "0:0",
        sets: SETS,
      }),
    );
    const select = screen.getByRole("combobox", { name: "Tree Spec" });
    fireEvent.keyDown(select, { key: "Enter" });
    fireEvent.keyDown(select, { key: "ArrowDown" });
    fireEvent.keyDown(select, { key: "Enter" });
    expect(onManageSpecs).toHaveBeenCalledExactlyOnceWith();
  });
});

test("fetches the tree again when the spec switch changes the tree version", async () => {
  const client = createMockClient();
  const getTree = vi.spyOn(client, "getTreeViewportData");
  await loadTree(client);
  const base = await currentBuild(client);
  expect(base.tree_version).toBe("3_30");
  const expectedFetches = getTree.mock.calls.length + ONE_FETCH;

  await switchTree(
    client,
    { ...base, active_spec: LEVELING.id, tree_version: "3_31" },
    { position: "second", title: "Tree 2" },
  );
  await waitFor(() => {
    expect(getTree).toHaveBeenCalledTimes(expectedFetches);
  });
  await switchTree(
    client,
    { ...base, active_spec: MAPPING.id, tree_version: "3_31" },
    { position: "first", title: "Default" },
  );
  expect(getTree).toHaveBeenCalledTimes(expectedFetches);
});
