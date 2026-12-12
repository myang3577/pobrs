// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { BuildDiff } from "../../../backend/types";
import { DiffTabs } from "./DiffTabs";
import { Modal } from "../Modal";

const EMPTY_DIFF: BuildDiff = {
  config: [],
  items: [],
  level_base: 90,
  level_target: 90,
  same_game: true,
  skills: [],
  stats: [],
  tree: {
    added_masteries: [],
    added_nodes: [],
    ascendancy_changed: false,
    changed_jewels: [],
    changed_masteries: [],
    changed_overrides: [],
    class_changed: false,
    removed_masteries: [],
    removed_nodes: [],
    shared_node_count: 0,
    weapon_set_diffs: [],
  },
  use_second_weapon_set_base: false,
  use_second_weapon_set_target: false,
};

function tabAt(tabs: readonly HTMLElement[], index: number): HTMLElement {
  const tab = tabs[index];
  if (tab === undefined) {
    throw new Error(`expected tab at index ${index}`);
  }
  return tab;
}

function panelLinks(
  tabs: readonly HTMLElement[],
  activeTab: HTMLElement,
): readonly {
  readonly hiddenMatches: boolean;
  readonly role: string;
}[] {
  return tabs.map((tab) => {
    const targetId = tab.getAttribute("aria-controls") ?? "";
    const target = document.querySelector(`[id="${targetId}"]`);
    return {
      hiddenMatches: target?.hasAttribute("hidden") === (tab !== activeTab),
      role: target?.getAttribute("role") ?? "",
    };
  });
}

function tabState(tab: HTMLElement): {
  readonly active: boolean;
  readonly labelledPanel: boolean;
  readonly selected: string | null;
  readonly tabIndex: string | null;
} {
  return {
    active: document.activeElement === tab,
    labelledPanel: screen.getByRole("tabpanel").getAttribute("aria-labelledby") === tab.id,
    selected: tab.getAttribute("aria-selected"),
    tabIndex: tab.getAttribute("tabindex"),
  };
}

const SWAPPED_DIFF: BuildDiff = {
  ...EMPTY_DIFF,
  use_second_weapon_set_base: false,
  use_second_weapon_set_target: true,
};

describe("diff tabs", () => {
  it("displays weapon swap differences in the header summary", () => {
    render(<DiffTabs diff={SWAPPED_DIFF} name="Alpha" />);
    expect(screen.getByText(/Weapon swap: Weapon Set I → Weapon Set II\./u)).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("links tabs to their panel and supports arrow, Home, and End keyboard navigation", () => {
    render(<DiffTabs diff={EMPTY_DIFF} name="Alpha" />);
    const tabs = screen.getAllByRole("tab");
    const statsTab = tabAt(tabs, 0);
    const treeTab = tabAt(tabs, 1);
    const configTab = tabAt(tabs, 4);
    const panel = screen.getByRole("tabpanel");

    expect({
      controls: statsTab.getAttribute("aria-controls") === panel.id,
      labelledBy: panel.getAttribute("aria-labelledby") === statsTab.id,
      links: panelLinks(tabs, statsTab),
      panelTabIndex: panel.getAttribute("tabindex"),
      statsTabIndex: statsTab.getAttribute("tabindex"),
      treeTabIndex: treeTab.getAttribute("tabindex"),
    }).toStrictEqual({
      controls: true,
      labelledBy: true,
      links: tabs.map(() => ({ hiddenMatches: true, role: "tabpanel" })),
      panelTabIndex: "0",
      statsTabIndex: "0",
      treeTabIndex: "-1",
    });

    statsTab.focus();
    fireEvent.keyDown(statsTab, { key: "ArrowRight" });
    expect(tabState(treeTab)).toStrictEqual({
      active: true,
      labelledPanel: true,
      selected: "true",
      tabIndex: "0",
    });

    fireEvent.keyDown(treeTab, { key: "End" });
    expect(tabState(configTab)).toStrictEqual({
      active: true,
      labelledPanel: true,
      selected: "true",
      tabIndex: "0",
    });

    fireEvent.keyDown(configTab, { key: "Home" });
    expect(tabState(statsTab)).toStrictEqual({
      active: true,
      labelledPanel: true,
      selected: "true",
      tabIndex: "0",
    });

    fireEvent.keyDown(statsTab, { key: "ArrowLeft" });
    expect(tabState(configTab)).toStrictEqual({
      active: true,
      labelledPanel: true,
      selected: "true",
      tabIndex: "0",
    });
  });

  it("excludes negative tabIndex tabs from modal focus wrap and includes the active tabpanel", () => {
    render(
      <Modal title="Compare" onClose={vi.fn<() => void>()}>
        <DiffTabs diff={EMPTY_DIFF} name="Alpha" />
      </Modal>,
    );
    const closeButton = screen.getByRole("button", { name: "Close" });
    const panel = screen.getByRole("tabpanel");

    // Shift+Tab from the first focusable item wraps to the active tabpanel,
    // Skipping unselected tabs.
    closeButton.focus();
    fireEvent.keyDown(document, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(panel);

    // Tab from the active tabpanel wraps back to Close.
    fireEvent.keyDown(document, { key: "Tab" });
    expect(document.activeElement).toBe(closeButton);
  });
});
